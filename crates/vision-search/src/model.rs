//! Reads and runs snowflake-arctic-embed-xs (Snowflake, Apache-2.0): a small BERT that turns a
//! text into 384 numbers, which are alike for texts that mean the same. The file is ONNX with its
//! weights packed to bytes; only the weights are taken from it.
use crate::tokens::Tokens;
use std::collections::HashMap;

/// The numbers for a text.
pub const WIDE: usize = 384;
const DEEP: usize = 1536;
const LAYERS: usize = 6;
const HEADS: usize = 12;
const HEAD: usize = WIDE / HEADS;
/// The most pieces of a text it reads.
const LONGEST: usize = 512;
/// Before a query, as the model was trained.
const ASKED: &str = "Represent this sentence for searching relevant passages: ";

/// One field of a protobuf message.
enum Item<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The fields of a protobuf message, up to one that is broken.
fn items(mut left: &[u8]) -> impl Iterator<Item = (u64, Item<'_>)> {
    fn number(left: &mut &[u8]) -> Option<u64> {
        let mut out = 0;
        for shift in (0..64).step_by(7) {
            let (byte, rest) = left.split_first()?;
            *left = rest;
            out |= u64::from(byte & 127) << shift;
            if *byte < 128 {
                return Some(out);
            }
        }
        None
    }
    std::iter::from_fn(move || {
        let key = number(&mut left)?;
        let long = match key & 7 {
            0 => return Some((key >> 3, Item::Number(number(&mut left)?))),
            1 => 8,
            2 => usize::try_from(number(&mut left)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let bytes = left.get(..long)?;
        left = &left[long..];
        Some((key >> 3, Item::Bytes(bytes)))
    })
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    let four = |b: &[u8; 4]| f32::from_le_bytes(*b);
    bytes.as_chunks::<4>().0.iter().map(four).collect()
}

/// A tensor's bytes, or its few numbers when they are listed one by one.
#[derive(Default)]
struct Tensor<'a> {
    raw: &'a [u8],
    floats: Vec<f32>,
    ints: Vec<u64>,
}

/// The weights of the file by their names, and which of them each multiplication takes.
fn read(file: &[u8]) -> (HashMap<&str, Tensor<'_>>, HashMap<&str, &str>) {
    let (mut tensors, mut used) = (HashMap::new(), HashMap::new());
    let graph = items(file).find_map(|(n, item)| match item {
        Item::Bytes(bytes) if n == 7 => Some(bytes),
        _ => None,
    });
    let text = |bytes| std::str::from_utf8(bytes).unwrap_or_default();
    for (kind, item) in items(graph.unwrap_or_default()) {
        let Item::Bytes(bytes) = item else { continue };
        if kind == 5 {
            let mut tensor = Tensor::default();
            let mut name = "";
            for (n, item) in items(bytes) {
                match (n, item) {
                    (4, Item::Bytes(b)) => tensor.floats.extend(floats(b)),
                    (5, Item::Number(v)) => tensor.ints.push(v),
                    (5, Item::Bytes(b)) => tensor.ints.extend(b.iter().map(|v| u64::from(*v))),
                    (8, Item::Bytes(b)) => name = text(b),
                    (9, Item::Bytes(b)) => tensor.raw = b,
                    _ => {}
                }
            }
            tensors.insert(name, tensor);
        } else if kind == 1 {
            let (mut inputs, mut name) = (Vec::new(), "");
            for (n, item) in items(bytes) {
                match (n, item) {
                    (1, Item::Bytes(b)) => inputs.push(text(b)),
                    (3, Item::Bytes(b)) => name = text(b),
                    _ => {}
                }
            }
            if let (Some(name), Some(weights)) = (name.strip_suffix("/MatMul_quant"), inputs.get(1))
            {
                used.insert(name, *weights);
            }
        }
    }
    (tensors, used)
}

/// Multiplies by weights kept as bytes, and adds.
struct Dense {
    /// The weights of each output in turn.
    weights: Vec<i8>,
    scale: Vec<f32>,
    bias: Vec<f32>,
}

impl Dense {
    fn put(&self, x: &[f32], out: &mut [f32]) {
        let rows = self.weights.chunks_exact(x.len());
        for (((row, scale), bias), out) in rows.zip(&self.scale).zip(&self.bias).zip(out) {
            *out = dot(row, x) * scale + bias;
        }
    }
}

/// Sixteen at a time, for the compiler to do them at once.
fn dot(a: &[i8], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; 16];
    for (a, b) in a
        .as_chunks::<16>()
        .0
        .iter()
        .zip(b.as_chunks::<16>().0.iter())
    {
        for i in 0..16 {
            sums[i] += f32::from(a[i]) * b[i];
        }
    }
    sums.iter().sum()
}

fn dot_floats(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; 16];
    for (a, b) in a
        .as_chunks::<16>()
        .0
        .iter()
        .zip(b.as_chunks::<16>().0.iter())
    {
        for i in 0..16 {
            sums[i] += a[i] * b[i];
        }
    }
    sums.iter().sum()
}

/// Brings a row to the same middle and spread as every other.
struct Norm {
    scale: Vec<f32>,
    bias: Vec<f32>,
}

impl Norm {
    fn apply(&self, row: &mut [f32]) {
        let n = row.len() as f32;
        let mean = row.iter().sum::<f32>() / n;
        let spread = (row.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n + 1e-12).sqrt();
        for ((v, scale), bias) in row.iter_mut().zip(&self.scale).zip(&self.bias) {
            *v = (*v - mean) / spread * scale + bias;
        }
    }
}

/// `x` times how likely a random number is below it.
fn gelu(x: f32) -> f32 {
    let z = x.abs() / std::f32::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly =
        0.254_829_6 + t * (-0.284_496_7 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)));
    let erf = 1.0 - poly * t * (-z * z).exp();
    0.5 * x * (1.0 + erf.copysign(x))
}

/// A table with a row of bytes for each piece or place.
struct Table {
    rows: Vec<u8>,
    scale: f32,
    zero: f32,
}

impl Table {
    fn add(&self, row: usize, out: &mut [f32]) {
        let from = row * WIDE;
        let row = self.rows.get(from..from + WIDE).unwrap_or_default();
        for (out, v) in out.iter_mut().zip(row) {
            *out += (f32::from(*v) - self.zero) * self.scale;
        }
    }
}

struct Layer {
    query: Dense,
    key: Dense,
    value: Dense,
    joined: Dense,
    first_norm: Norm,
    deep: Dense,
    back: Dense,
    last_norm: Norm,
}

pub struct Model {
    tokens: Tokens,
    pieces: Table,
    places: Table,
    kinds: Table,
    norm: Norm,
    layers: Vec<Layer>,
}

impl Model {
    /// From the model's file and its `tokenizer.json`. `None` when they are not what they should be.
    pub fn new(file: &[u8], tokenizer: &[u8]) -> Option<Self> {
        let (tensors, used) = read(file);
        let list = |name: &str, n: usize| {
            let tensor = tensors.get(name)?;
            let out = if tensor.raw.is_empty() {
                tensor.floats.clone()
            } else {
                floats(tensor.raw)
            };
            (out.len() == n).then_some(out)
        };
        let table = |name: &str, rows: usize| {
            let raw = tensors.get(&*format!("{name}_quantized"))?.raw;
            let zero = tensors.get(&*format!("{name}_zero_point"))?;
            let zero = zero
                .ints
                .first()
                .map(|v| *v as u8)
                .or(zero.raw.first().copied());
            (raw.len() == rows * WIDE).then_some(Table {
                rows: raw.to_vec(),
                scale: list(&format!("{name}_scale"), 1)?[0],
                zero: f32::from(zero.unwrap_or(0)),
            })
        };
        let dense = |name: &str, wide: usize, high: usize| {
            let weights = used.get(&*format!("/encoder/{}", name.replace("layer/", "layer.")))?;
            let weights = weights.strip_suffix("_quantized")?;
            let raw = tensors.get(&*format!("{weights}_quantized"))?.raw;
            let zero = tensors.get(&*format!("{weights}_zero_point"))?;
            // Packed around nothing, so there is nothing to take away.
            let even = zero.ints.iter().all(|v| *v == 0) && zero.raw.iter().all(|v| *v == 0);
            if raw.len() != wide * high || !even {
                return None;
            }
            Some(Dense {
                weights: (0..high)
                    .flat_map(|o| (0..wide).map(move |i| raw[i * high + o] as i8))
                    .collect(),
                scale: list(&format!("{weights}_scale"), high)?,
                bias: list(&format!("encoder.{}.bias", name.replace('/', ".")), high)?,
            })
        };
        let norm = |name: &str| {
            Some(Norm {
                scale: list(&format!("{name}.weight"), WIDE)?,
                bias: list(&format!("{name}.bias"), WIDE)?,
            })
        };
        let layer = |i: usize| {
            Some(Layer {
                query: dense(&format!("layer/{i}/attention/self/query"), WIDE, WIDE)?,
                key: dense(&format!("layer/{i}/attention/self/key"), WIDE, WIDE)?,
                value: dense(&format!("layer/{i}/attention/self/value"), WIDE, WIDE)?,
                joined: dense(&format!("layer/{i}/attention/output/dense"), WIDE, WIDE)?,
                first_norm: norm(&format!("encoder.layer.{i}.attention.output.LayerNorm"))?,
                deep: dense(&format!("layer/{i}/intermediate/dense"), WIDE, DEEP)?,
                back: dense(&format!("layer/{i}/output/dense"), DEEP, WIDE)?,
                last_norm: norm(&format!("encoder.layer.{i}.output.LayerNorm"))?,
            })
        };
        Some(Self {
            tokens: Tokens::read(tokenizer)?,
            pieces: table("embeddings.word_embeddings.weight", 30522)?,
            places: table("embeddings.position_embeddings.weight", LONGEST)?,
            kinds: table("embeddings.token_type_embeddings.weight", 2)?,
            norm: norm("embeddings.LayerNorm")?,
            layers: (0..LAYERS).map(layer).collect::<Option<_>>()?,
        })
    }

    /// What `text` means. Two of these multiplied and summed up say how alike they are.
    pub fn text(&self, text: &str) -> Vec<f32> {
        self.run(&self.tokens.cut(text, LONGEST))
    }

    /// What is looked for with `text`.
    pub fn query(&self, text: &str) -> Vec<f32> {
        self.text(&format!("{ASKED}{text}"))
    }

    fn run(&self, ids: &[u32]) -> Vec<f32> {
        let n = ids.len();
        let mut x = vec![0.0f32; n * WIDE];
        for (i, (row, id)) in x.as_chunks_mut::<WIDE>().0.iter_mut().zip(ids).enumerate() {
            self.pieces.add(*id as usize, row);
            self.places.add(i, row);
            self.kinds.add(0, row);
            self.norm.apply(row);
        }
        let [mut q, mut k, mut v] = [(); 3].map(|()| vec![0.0f32; n * WIDE]);
        let (mut mixed, mut out, mut deep) = (vec![0.0; WIDE], vec![0.0; WIDE], vec![0.0; DEEP]);
        let mut heed = vec![0.0f32; n];
        for layer in &self.layers {
            for (i, row) in x.as_chunks::<WIDE>().0.iter().enumerate() {
                let at = i * WIDE..(i + 1) * WIDE;
                layer.query.put(row, &mut q[at.clone()]);
                layer.key.put(row, &mut k[at.clone()]);
                layer.value.put(row, &mut v[at]);
            }
            for (i, row) in x.as_chunks_mut::<WIDE>().0.iter_mut().enumerate() {
                mixed.fill(0.0);
                for head in 0..HEADS {
                    let part = |of: usize| of * WIDE + head * HEAD..of * WIDE + (head + 1) * HEAD;
                    let asked = &q[part(i)];
                    for (j, heed) in heed.iter_mut().enumerate() {
                        *heed = dot_floats(asked, &k[part(j)]) / (HEAD as f32).sqrt();
                    }
                    let most = heed.iter().copied().fold(f32::MIN, f32::max);
                    heed.iter_mut().for_each(|h| *h = (*h - most).exp());
                    let all: f32 = heed.iter().sum();
                    let mixed = &mut mixed[head * HEAD..(head + 1) * HEAD];
                    for (j, heed) in heed.iter().enumerate() {
                        for (m, v) in mixed.iter_mut().zip(&v[part(j)]) {
                            *m += heed / all * v;
                        }
                    }
                }
                layer.joined.put(&mixed, &mut out);
                row.iter_mut().zip(&out).for_each(|(x, o)| *x += o);
                layer.first_norm.apply(row);
                layer.deep.put(row, &mut deep);
                deep.iter_mut().for_each(|v| *v = gelu(*v));
                layer.back.put(&deep, &mut out);
                row.iter_mut().zip(&out).for_each(|(x, o)| *x += o);
                layer.last_norm.apply(row);
            }
        }
        x.truncate(WIDE);
        let long = x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
        x.iter_mut().for_each(|v| *v /= long);
        x
    }
}
