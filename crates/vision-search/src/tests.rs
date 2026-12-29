use super::*;

fn doc(title: &str, about: &str, module: &str) -> Doc {
    Doc {
        title: title.into(),
        about: about.into(),
        module: module.into(),
        ..Doc::default()
    }
}

fn index() -> Index {
    Index::new(vec![
        Doc {
            first: true,
            ..doc("OverflowParticles", "How each particle looks.", "")
        },
        doc("Hide the crosshair", "In menus and chests.", "Crosshair"),
        doc("Crosshair colour", "", "Crosshair"),
        doc("Text shadow", "Behind the chat's text.", "Better Chat"),
        doc("Smooth scrolling", "For the chat and lists.", "Better Chat"),
        doc("BetterHurtCam", "", "Steady View"),
        Doc {
            place: vec!["General".into(), "Overlays".into()],
            tags: vec!["burning".into()],
            ..doc("Fire height", "", "Overlays")
        },
        doc("Batteries", "", "Status"),
    ])
}

#[track_caller]
fn top(query: &str) -> String {
    let index = index();
    let found = index.rank(query, &Params::default(), None);
    found
        .first()
        .map_or(String::new(), |i| index.docs[*i].title.clone())
}

#[test]
fn words_are_cut_as_they_are_typed() {
    let cut = |t: &str| words::cut(t).into_iter().map(|w| w.0).collect::<Vec<_>>();
    assert_eq!(
        cut("OverflowParticles' colours"),
        ["overflowparticle", "overflow", "particle", "colour"]
    );
    assert_eq!(cut("The player's Élytra"), ["the", "player", "elytra"]);
    assert_eq!(cut("HUDEditor"), ["hudeditor", "hud", "editor"]);
    assert_eq!(cut("glass boxes, bodies"), ["glass", "boxe", "body"]);
    let joins: Vec<String> = words::joins("BetterHurtCam")
        .into_iter()
        .map(|w| w.0)
        .collect();
    assert_eq!(joins, ["betterhurt", "hurtcam"]);
    assert_eq!(
        words::query("Hide the cros"),
        (vec!["hide".into(), "the".into(), "cro".into()], true)
    );
    assert!(!words::query("hide ").1);
}

#[test]
fn a_letter_may_be_wrong() {
    for (a, b) in [
        ("hud", "hud"),
        ("chat", "cht"),
        ("chat", "chatt"),
        ("chat", "caht"),
        ("chat", "chaz"),
    ] {
        assert!(words::near(a, b) && words::near(b, a), "{a} {b}");
    }
    assert!(!words::near("chat", "caz") && !words::near("chat", "chatter"));
}

#[test]
fn the_right_thing_comes_first() {
    assert_eq!(top("crosshair colour"), "Crosshair colour");
    assert_eq!(top("cross"), "Crosshair colour");
    assert_eq!(top("hide crosshair"), "Hide the crosshair");
    assert_eq!(top("shadw"), "Text shadow");
    assert_eq!(top("chat scrolling"), "Smooth scrolling");
    assert_eq!(top("particle"), "OverflowParticles");
    assert_eq!(top("hurtcam"), "BetterHurtCam");
    assert_eq!(top("burning"), "Fire height");
    assert_eq!(top("batterys"), "Batteries");
    assert_eq!(top("qqqq"), "");
    assert_eq!(top("  "), "");
}

#[test]
fn meaning_finds_what_no_word_does() {
    let index = index();
    let mut like = vec![0.5; index.docs.len()];
    like[6] = 0.93;
    like[5] = 0.81;
    let found = index.rank("less flames on my screen", &Params::default(), Some(&like));
    assert_eq!(index.docs[found[0]].title, "Fire height");
}

#[test]
fn a_document_tells_its_place() {
    let doc = &index().docs[6];
    assert_eq!(doc.told(), "Fire height\nOverlays\nburning\nOverlays");
}

#[test]
fn what_is_learned_is_kept() {
    let folder = std::env::temp_dir().join(format!("vision-search-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut bytes = b"VISMEAN1".to_vec();
    bytes.extend([7; 8 + 384]);
    std::fs::write(folder.join("learned.bin"), &bytes).unwrap();
    assert_eq!(meaning::tests_round(&folder), bytes);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The model's files are not in the repository: `VISION_SEARCH_MODEL` is a folder with
/// `model_int8.onnx` and `tokenizer.json`.
fn model() -> Option<Model> {
    let folder = std::path::PathBuf::from(std::env::var_os("VISION_SEARCH_MODEL")?);
    let read = |name| std::fs::read(folder.join(name)).unwrap();
    Some(Model::new(&read("model_int8.onnx"), &read("tokenizer.json")).expect("the model"))
}

fn alike(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[test]
fn the_model_knows_what_is_alike() {
    let Some(model) = model() else { return };
    let fire = model.query("less fire on my screen");
    let near = model.text("Fire height\nHow much of the view the flames cover when you burn.");
    let far = model.text("Chat timestamps\nThe time next to each message.");
    let (near, far) = (alike(&fire, &near), alike(&fire, &far));
    println!("{near} {far}");
    assert!(near > far + 0.15);
}

/// SmartSearch's own questions on its own documents: `VISION_SEARCH_EVAL` is its folder of tests.
#[test]
fn smartsearchs_questions_are_answered() {
    let Some(folder) = std::env::var_os("VISION_SEARCH_EVAL").map(std::path::PathBuf::from) else {
        return;
    };
    let json = std::fs::read(folder.join("resources/smartsearch-documents.json")).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let mut ids = Vec::new();
    let mut docs = Vec::new();
    for one in json.as_array().unwrap() {
        let scopes: Vec<&str> = one["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s.as_str())
            .collect();
        let of = &one["metadata"];
        let text = |key: &str| of[key].as_str().unwrap_or_default().to_owned();
        ids.push(one["id"].as_str().unwrap().to_owned());
        docs.push(Doc {
            title: text("title"),
            about: text("description"),
            module: text("modTitle"),
            module_about: text("modDescription"),
            place: ["category", "subcategory", "section", "path"]
                .map(text)
                .to_vec(),
            tags: of["tags"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|t| t.as_str())
                .map(String::from)
                .collect(),
            first: scopes.contains(&"mods"),
            last: one["id"]
                .as_str()
                .unwrap()
                .starts_with("soundtweaks.json::"),
        });
    }
    let index = Index::new(docs);
    let model = model();
    let meant: Option<Vec<Vec<f32>>> = model.as_ref().map(|model| {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out = std::sync::Mutex::new(vec![Vec::new(); index.docs.len()]);
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(doc) = index.docs.get(i) else { break };
                        if !doc.last {
                            let meant = model.text(&doc.told());
                            out.lock().unwrap()[i] = meant;
                        }
                    }
                });
            }
        });
        out.into_inner().unwrap()
    });
    let questions = std::fs::read_to_string(
        folder.join("kotlin/org/polyfrost/smartsearch/eval/CuratedQueries.kt"),
    )
    .unwrap();
    for with_model in [false, true] {
        let (mut n, mut first, mut five, mut found, mut mrr) = (0, 0, 0, 0, 0.0);
        for line in questions
            .lines()
            .filter(|l| l.trim().starts_with("curated(\""))
        {
            let parts: Vec<&str> = line.split('"').collect();
            let (query, right) = (parts[1], &parts[3..]);
            let like: Option<Vec<f32>> = match (&model, &meant) {
                (Some(model), Some(meant)) if with_model => {
                    let asked = model.query(query);
                    Some(
                        meant
                            .iter()
                            .map(|m| (1.0 + alike(m, &asked)) / 2.0)
                            .collect(),
                    )
                }
                _ => None,
            };
            let ranked = index.rank(query, &Params::default(), like.as_deref());
            let ranked: Vec<usize> = ranked
                .into_iter()
                .filter(|i| !index.docs[*i].first)
                .collect();
            let at = ranked.iter().position(|i| right.contains(&&*ids[*i]));
            n += 1;
            first += usize::from(at == Some(0));
            five += usize::from(at.is_some_and(|a| a < 5));
            found += usize::from(at.is_some());
            mrr += at.map_or(0.0, |a| 1.0 / (a + 1) as f32);
            if at != Some(0) && with_model {
                println!(
                    "{query}: {at:?}, first {:?}",
                    ranked.first().map(|i| &ids[*i])
                );
            }
        }
        println!(
            "model {with_model}: {n} questions, first {first}, in five {five}, found {found}, MRR {}",
            mrr / n as f32
        );
        assert!(!with_model || model.is_none() || mrr / n as f32 > 0.6);
    }
}
