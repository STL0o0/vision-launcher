// The world behind the title: a voxel landscape, built once and then drawn as a game does.
// The mouse is the sun. Below the horizon it is night.
{
const canvas = document.getElementById('world'), gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'high-performance' });
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
const N = 256, WATER = 12;

// Heights and what each column is made of
function land() {
  const at = (x, z) => { const s = Math.sin(x * 127.1 + z * 311.7) * 43758.5453; return s - Math.floor(s); };
  const soft = t => t * t * (3 - 2 * t);
  const noise = (x, z) => {
    const i = Math.floor(x), j = Math.floor(z), u = soft(x - i), v = soft(z - j);
    return (at(i, j) * (1 - u) + at(i + 1, j) * u) * (1 - v) + (at(i, j + 1) * (1 - u) + at(i + 1, j + 1) * u) * v;
  };
  const px = new Uint8Array(N * N * 4), top = (x, z) => px[(z * N + x) * 4];
  const put = (x, z, h, kind) => { if (x >= 0 && z >= 0 && x < N && z < N) { const i = (z * N + x) * 4; if (h > px[i]) { px[i] = h; px[i + 1] = kind; } } };
  for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    let n = noise(x / 46, z / 46) * .55 + noise(x / 19 + 9, z / 19) * .28 + noise(x / 8, z / 8 + 5) * .12;
    const ridge = 1 - Math.abs(noise(x / 60 + 40, z / 60) * 2 - 1);
    const far = Math.min(1, Math.max(0, (z - 70) / 110));
    const bay = Math.exp(-(((x - 128) / 54) ** 2)) * Math.max(0, 1 - z / 150) * 26;
    const h = Math.round(4 + n * 26 + ridge ** 3 * far * 58 - bay);
    put(x, z, Math.max(1, h), h <= WATER + 1 ? 1 : h > 54 + at(x, z) * 5 ? 3 : h > 36 + at(z, x) * 6 ? 2 : 0);
  }
  // Spruces, a cone of leaves each
  for (let k = 0; k < 2600; k++) {
    const x = Math.floor(at(k, 1.7) * N), z = Math.floor(at(k, 9.2) * N), g = top(x, z), kind = px[(z * N + x) * 4 + 1];
    if (kind !== 0 || g < WATER + 2 || noise(x / 14 + 70, z / 14) < .47) continue;
    const tall = 7 + Math.floor(at(k, 3.3) * 5);
    for (let dz = -2; dz <= 2; dz++) for (let dx = -2; dx <= 2; dx++) {
      const d = Math.abs(dx) + Math.abs(dz);
      if (d < 4) put(x + dx, z + dz, g + tall - d * 2 - (d ? 1 : 0), 4);
    }
  }
  // A bank close by, with a cabin whose windows are lit at night
  const set = (x, z, h, kind) => { const i = (z * N + x) * 4; px[i] = h; px[i + 1] = kind; };
  for (let z = 14; z < 44; z++) for (let x = 132; x < 176; x++) {
    const d = Math.hypot((x - 154) / 21, (z - 29) / 14) + (at(x >> 1, z >> 1) - .5) * .16;
    if (d < 1.12) set(x, z, d > 1 ? WATER : d > .86 ? WATER + 1 : d > .62 ? WATER + 2 : WATER + 3, d > .86 ? 1 : 0);
  }
  const g = WATER + 3;
  for (let dz = 0; dz < 8; dz++) for (let dx = 0; dx < 9; dx++) set(144 + dx, 25 + dz, g + 5 + Math.min(dx, 8 - dx), 5);
  for (const [x, z, tall] of [[158, 24, 9], [140, 33, 8], [156, 35, 11], [163, 31, 10], [149, 37, 9], [139, 26, 6]])
    for (let dz = -2; dz <= 2; dz++) for (let dx = -2; dx <= 2; dx++) { const d = Math.abs(dx) + Math.abs(dz); if (d < 4) put(x + dx, z + dz, g + tall - d * 2 - (d ? 1 : 0), 4); }
  return px;
}

// The blocks' textures, 16 by 16 and painted here: these are not Minecraft's own files
const [TOP, SIDE, DIRT, SAND, STONE, SNOW, SNOWY, LEAVES, PLANKS, ROOF, WINDOW, WAVES] = Array(12).keys();
function paint() {
  const px = new Uint8Array(12 * 16 * 16 * 4);
  let seed = 7; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647, pick = list => list[Math.floor(rnd() * list.length)];
  const put = (t, x, y, c, k = 1) => { const i = (t * 256 + (y & 15) * 16 + (x & 15)) * 4; for (let j = 0; j < 3; j++) px[i + j] = Math.min(255, c[j] * k); px[i + 3] = 255; };
  const each = f => { for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) f(x, y); };
  const earth = [[134, 96, 67], [121, 85, 58], [150, 108, 74], [104, 73, 50], [134, 96, 67], [121, 85, 58]], green = [[104, 152, 62], [92, 138, 54], [116, 166, 70], [82, 124, 48], [98, 146, 58]];
  const ice = [[245, 250, 252], [236, 244, 250], [250, 253, 254], [228, 238, 246]];
  const soil = t => { each((x, y) => put(t, x, y, pick(earth))); for (let k = 0; k < 5; k++) put(t, rnd() * 16 | 0, rnd() * 16 | 0, [138, 134, 130]); };
  // Short strokes of one shade, as in stone and leaves
  const strokes = (t, shades, count, long) => { for (let k = 0; k < count; k++) { const x = rnd() * 16 | 0, y = rnd() * 16 | 0, c = pick(shades), n = 1 + rnd() * long | 0; for (let i = 0; i < n; i++) put(t, x + i, y, c); } };
  const cap = (t, shades) => { soil(t); for (let x = 0; x < 16; x++) { const n = 2 + (rnd() * 3 | 0); for (let y = 0; y < n; y++) put(t, x, y, pick(shades), y === n - 1 ? .82 : 1); } };
  each((x, y) => put(TOP, x, y, pick(green)));
  cap(SIDE, green); soil(DIRT); cap(SNOWY, ice);
  each((x, y) => put(SAND, x, y, pick([[219, 207, 163], [212, 199, 153], [226, 215, 174], [203, 189, 142], [219, 207, 163]])));
  each((x, y) => put(STONE, x, y, [126, 126, 127])); strokes(STONE, [[112, 112, 113], [137, 137, 138], [118, 118, 119], [104, 104, 106]], 46, 5);
  each((x, y) => put(SNOW, x, y, pick(ice)));
  each((x, y) => put(LEAVES, x, y, pick([[58, 92, 58], [48, 78, 49], [68, 106, 67], [38, 62, 40]]))); strokes(LEAVES, [[18, 32, 22], [24, 42, 28], [78, 118, 75]], 34, 3);
  const boards = (t, a) => each((x, y) => {
    const row = y >> 2, seam = (y & 3) === 3, joint = x === [7, 15, 3, 11][row];
    put(t, x, y, a, seam ? .62 : joint ? .7 : [1, .93, 1.07, .97][(x * 3 + row * 5 + (rnd() * 2 | 0)) >> 2 & 3]);
  });
  boards(PLANKS, [162, 130, 78]); boards(ROOF, [96, 66, 40]);
  boards(WINDOW, [162, 130, 78]);
  for (let y = 2; y < 14; y++) for (let x = 2; x < 14; x++) { const bar = x === 2 || y === 2 || x === 13 || y === 13 || x === 7 || y === 7; put(WINDOW, x, y, bar ? [92, 64, 40] : x + y === 9 || x + y === 20 ? [190, 216, 226] : [128, 164, 184]); if (!bar) px[(WINDOW * 256 + y * 16 + x) * 4 + 3] = 0; }
  each((x, y) => put(WAVES, x, y, [128, 128, 128])); strokes(WAVES, [[168, 168, 168], [104, 104, 104], [150, 150, 150], [198, 198, 198]], 26, 7);
  return px;
}

// Only the faces the camera can ever see: it stays where it is and looks along z
function faces(px) {
  const h = (x, z) => x < 0 || z < 0 || x >= N || z >= N ? 0 : px[(z * N + x) * 4], out = [];
  const quad = (n, a, b, c, d) => { for (const v of [a, b, c, a, c, d]) out.push(v[0], v[1], v[2], n); };
  const low = WATER - 1;
  for (let z = 8; z < N; z++) for (let x = 0; x < N; x++) {
    const y = h(x, z); if (y <= low || Math.abs(x - 128) > (z - 7) * 1.7 + 12) continue;
    // A row of equal tops is one face
    if (x === 0 || h(x - 1, z) !== y || Math.abs(x - 129) > (z - 7) * 1.7 + 12) {
      let e = x + 1; while (e < N && h(e, z) === y) e++;
      quad(0, [x, y, z], [x, y, z + 1], [e, y, z + 1], [e, y, z]);
    }
    const front = Math.max(h(x, z - 1), low), left = Math.max(h(x - 1, z), low), right = Math.max(h(x + 1, z), low);
    if (front < y) quad(3, [x, front, z], [x, y, z], [x + 1, y, z], [x + 1, front, z]);
    if (left < y && x > 120) quad(1, [x, left, z], [x, left, z + 1], [x, y, z + 1], [x, y, z]);
    if (right < y && x < 136) quad(2, [x + 1, right, z], [x + 1, y, z], [x + 1, y, z + 1], [x + 1, right, z + 1]);
  }
  return new Uint16Array(out);
}

const shared = `#version 300 es
precision highp float;precision highp int;precision highp sampler2DArray;
uniform sampler2D map,shade,mirror;uniform sampler2DArray tiles;
uniform vec2 size;uniform vec3 eye,sun;uniform mat3 cam;uniform float time,zoom,flip;
const float W=${WATER}.,L=W-.12;const int N=${N};
`;
const place = `
vec4 onto(vec3 p){vec3 v=(p-eye)*cam;return vec4(v.x*zoom*size.y/size.x,v.y*zoom,v.z*1.0003-.2,v.z);}`;
const screen = shared + `void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,1,1);}`;
const look = shared + `out vec4 color;
float hash(vec3 p){p=fract(p*.1031);p+=dot(p,p.zyx+31.32);return fract((p.x+p.y)*p.z);}
vec2 cell(ivec2 c){return c.x<0||c.y<0||c.x>=N||c.y>=N?vec2(0):texelFetch(map,c,0).rg*255.;}
float day(){return smoothstep(-.12,.22,sun.y);}
float dusk(){return exp(-pow((sun.y-.03)*7.,2.));}
vec3 sky(vec3 d,bool disc){
  float up=max(d.y,0.),a=day(),k=dusk(),near=max(dot(d,sun),0.);
  vec3 c=mix(vec3(.035,.05,.10),vec3(.22,.45,.86),a);
  vec3 low=mix(vec3(.07,.10,.20),vec3(.70,.84,.97),a);
  low=mix(low,vec3(1.,.50,.27),k*(.45+.55*near));
  c=mix(low,c,1.-exp(-up*4.5));
  c+=vec3(1.,.62,.35)*pow(near,7.)*.30*(k+.25*a);
  if(disc){
    vec3 r=normalize(cross(vec3(0,1,0),sun)),u=cross(sun,r);
    vec2 q=vec2(dot(d,r),dot(d,u))/max(dot(d,sun),.01);
    if(dot(d,sun)>0.){float e=max(abs(q.x),abs(q.y));c+=vec3(1.,.72,.42)*.5*exp(-max(e-.05,0.)*16.);if(e<.05)c=vec3(1.,.96,.82)*1.15;}
    vec3 g=floor(d*150.);float star=step(.9965,hash(g+7.))*(1.-a)*smoothstep(.02,.25,d.y);
    c+=star*(.45+.55*hash(g))*(.7+.3*sin(time*2.+hash(g)*40.));
    // Clouds, flat blocks high up
    if(d.y>.03){vec2 p=(eye.xz+d.xz*(110.-eye.y)/d.y+vec2(time*1.4,0))/22.;vec2 i=floor(p);
      float o=step(.62,hash(vec3(floor(i/2.),3.))*.6+hash(vec3(i,1.))*.4);
      c=mix(c,mix(vec3(.10,.13,.22),mix(vec3(1.),vec3(1.,.66,.5),k),a),o*.75*smoothstep(.03,.16,d.y));}
  }
  return c;}
vec4 done(vec3 c){c=c/(1.+c*.12);return vec4(pow(clamp(c,0.,1.),vec3(.94)),1);}
`;
const programs = {
  // How high the shadow reaches above every half block
  shade: [screen, look + `void main(){
    vec2 at=gl_FragCoord.xy*.5,way=normalize(sun.xz);float slope=sun.y/length(sun.xz),top=0.,s=.5;
    for(int i=0;i<60;i++){top=max(top,cell(ivec2(floor(at+way*s))).x-s*slope);s+=.8+s*.02;}
    color=vec4(floor(top)/255.,fract(top),0,1);}`],
  land: [shared + place + `layout(location=0)in vec4 a;out vec3 p;flat out vec3 n;
    void main(){p=a.xyz;n=a.w<.5?vec3(0,1,0):a.w<1.5?vec3(-1,0,0):a.w<2.5?vec3(1,0,0):vec3(0,0,-1);
    gl_Position=onto(vec3(p.x,flip>0.?2.*L-p.y:p.y,p.z));}`, look + stuffHere() + `in vec3 p;flat in vec3 n;
    void main(){
      if(flip>0.&&p.y<L)discard;
      float t=distance(p,eye),a=day(),s=max(dot(n,sun),0.),k=cell(ivec2(floor((p-n*.01).xz))).y;
      if(s>0.){vec2 h=texelFetch(shade,clamp(ivec2((p.xz+n.xz*.26)*2.),ivec2(0),ivec2(N*2-1)),0).rg;if(h.x*255.+h.y>p.y+.06)s=0.;}
      vec4 m=stuff(p,n,k,t);
      // Darker in the corners
      float hide=0.;if(n.y>.5&&t<120.){ivec2 i=ivec2(floor(p.xz));vec2 f=fract(p.xz);
        hide+=step(p.y+.5,cell(i+ivec2(1,0)).x)*f.x*f.x+step(p.y+.5,cell(i-ivec2(1,0)).x)*(1.-f.x)*(1.-f.x);
        hide+=step(p.y+.5,cell(i+ivec2(0,1)).x)*f.y*f.y+step(p.y+.5,cell(i-ivec2(0,1)).x)*(1.-f.y)*(1.-f.y);}
      vec3 warm=mix(vec3(1.,.95,.86),vec3(1.,.55,.28),dusk());
      vec3 around=mix(vec3(.10,.14,.27),vec3(.72,.78,.88),a)*(.74+.26*n.y+.12*abs(n.x));
      vec3 r=m.rgb*(around*(1.-.45*min(hide,1.))+warm*s*1.15*smoothstep(-.02,.12,sun.y));
      r=mix(r,vec3(1.,.72,.34),(1.-m.a)*(1.-a*.85));
      vec3 d=(p-eye)/t;r=mix(r,sky(normalize(vec3(d.x,max(d.y,0.),d.z)),false),1.-exp(-pow(t/235.,2.2)));
      color=flip>0.?vec4(r,1):done(r);}`],
  water: [shared + place + `out vec3 p;void main(){vec2 c=vec2(gl_VertexID&1,gl_VertexID>>1);p=vec3(mix(-700.,960.,c.x),L,mix(7.,700.,c.y));gl_Position=onto(p);}`,
    look + `in vec3 p;void main(){
      vec3 v=p-eye;float t=length(v);v/=t;vec2 q=floor(p.xz*2.)/2.;
      float a=sin(q.x*.9+time*1.1)+sin(q.y*1.3-time*.9)+sin((q.x+q.y)*.6+time*.7);
      vec2 m=vec2(a*.010,cos(q.y*1.1+time)*.014);
      vec3 c=texture(mirror,gl_FragCoord.xy/size+m*vec2(.7,1.6)*min(1.,30./t)).rgb;
      float f=.32+.68*pow(1.-max(-v.y+m.y,0.),3.),wave=textureLod(tiles,vec3(p.xz+vec2(floor(time*3.)/16.,0.),11.),max(0.,log2(t*32./(size.y*zoom)))).r;
      c=mix(mix(vec3(.02,.05,.10),vec3(.07,.24,.36),day())*(.55+.9*wave),c,f);
      color=done(mix(c,sky(normalize(vec3(v.x,0.,v.z)),false),1.-exp(-pow(t/260.,2.4))));}`],
  sky: [screen, look + `void main(){vec3 d=normalize(cam*vec3((gl_FragCoord.xy*2.-size)/size.y,zoom));
    vec3 c=sky(flip>0.?vec3(d.x,abs(d.y),d.z):d,true);color=flip>0.?vec4(c,1):done(c);}`],
};
function stuffHere() { return `// The block's texture at a spot, blurred with distance; a window's panes have no alpha
vec4 stuff(vec3 p,vec3 n,float k,float t){
  vec3 q=p-n*.01;float top=cell(ivec2(floor(q.xz))).x,first=step(top-1.,floor(q.y));
  vec2 uv=n.y>.5?fract(p.xz):vec2(fract(abs(n.x)>.5?p.z:p.x),1.-fract(q.y));float tile;
  if(k<.5)tile=n.y>.5?0.:first>.5?1.:2.;
  else if(k<1.5)tile=3.;
  else if(k<2.5)tile=4.;
  else if(k<3.5)tile=n.y>.5?5.:first>.5?6.:4.;
  else if(k<4.5)tile=7.;
  else{tile=n.y>.5||floor(q.y)>=W+8.?9.:8.;
    if(n.y<.5&&floor(q.y)==W+5.&&mod(floor(p.x*abs(n.z)+p.z*abs(n.x)),3.)<.5)tile=10.;}
  vec4 c=textureLod(tiles,vec3(uv,tile),max(0.,log2(t*32./(size.y*zoom))-.35));
  return vec4(pow(c.rgb,vec3(1.18))*1.12*(.94+.12*hash(floor(q))),c.a);}
`; }

const plain = () => canvas.parentElement.classList.add('flat');
if (!gl) plain(); else {
  const made = {};
  for (const [name, [vertex, fragment]] of Object.entries(programs)) {
    const program = gl.createProgram();
    const parts = [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]].map(([type, text]) => { const s = gl.createShader(type); gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s); return s; });
    gl.linkProgram(program); made[name] = { program, parts };
  }
  const bad = Object.values(made).filter(m => !gl.getProgramParameter(m.program, gl.LINK_STATUS));
  if (bad.length) { console.warn(bad.flatMap(m => m.parts.map(s => gl.getShaderInfoLog(s))).join('\n')); plain(); }
  else {
    for (const m of Object.values(made)) {
      gl.useProgram(m.program); m.at = {};
      for (const n of ['size', 'eye', 'sun', 'cam', 'time', 'zoom', 'flip']) m.at[n] = gl.getUniformLocation(m.program, n);
      ['map', 'tiles', 'shade', 'mirror'].forEach((n, i) => gl.uniform1i(gl.getUniformLocation(m.program, n), i));
    }
    const texture = (unit, kind, settings) => { const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(kind, t); for (const [k, v] of settings) gl.texParameteri(kind, k, v); return t; };
    const flat = f => [[gl.TEXTURE_MIN_FILTER, f], [gl.TEXTURE_MAG_FILTER, f], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]];
    const world = land();
    texture(0, gl.TEXTURE_2D, flat(gl.NEAREST)); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, N, N, 0, gl.RGBA, gl.UNSIGNED_BYTE, world);
    texture(1, gl.TEXTURE_2D_ARRAY, [[gl.TEXTURE_MIN_FILTER, gl.NEAREST_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.NEAREST]]);
    gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA, 16, 16, 12, 0, gl.RGBA, gl.UNSIGNED_BYTE, paint()); gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
    const target = (unit, filter) => { const t = texture(unit, gl.TEXTURE_2D, flat(filter)), f = gl.createFramebuffer(); return { t, f, unit }; };
    const sized = (o, w, h, deep) => {
      gl.activeTexture(gl.TEXTURE0 + o.unit); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, o.f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, o.t, 0);
      if (deep) { o.d ||= gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, o.d); gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, w, h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, o.d); }
    };
    const shadow = target(2, gl.NEAREST), mirror = target(3, gl.LINEAR); sized(shadow, N * 2, N * 2);
    const mesh = faces(world), count = mesh.length / 4, box = gl.createVertexArray(), none = gl.createVertexArray();
    gl.bindVertexArray(box); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 4, gl.UNSIGNED_SHORT, false, 0, 0);
    gl.enable(gl.CULL_FACE); gl.depthFunc(gl.LEQUAL);

    const zoom = 1.55; let goal = [.42, .40], now = [.42, -.25], held = -1e9, share = 1, seen = true, last = 0, slow = 0, frames = 0, falls = 0, shaded = [0, 0, 0], asked = false;
    let bounds = canvas.getBoundingClientRect(); const measure = () => { bounds = canvas.getBoundingClientRect(); };
    addEventListener('scroll', measure, { passive: true });
    const next = () => { if (!asked) { asked = true; requestAnimationFrame(draw); } };
    const move = e => {
      if (e.clientY > bounds.bottom) return;
      goal = [((e.clientX - bounds.left) * 2 - bounds.width) / bounds.height, 1 - (e.clientY - bounds.top) / bounds.height * 2]; held = performance.now();
      document.getElementById('hint').classList.add('done'); if (still) next();
    };
    addEventListener('pointermove', move, { passive: true }); addEventListener('pointerdown', move, { passive: true });
    new IntersectionObserver(e => { seen = e[0].isIntersecting; if (seen) next(); }).observe(canvas);
    addEventListener('resize', () => { measure(); next(); });
    function draw(ms) {
      asked = false; if (!seen) return;
      const dt = Math.min(ms - last, 100); last = ms;
      // Less sharp only where the graphics card can't keep up
      if (dt > 0 && dt < 100) { slow += dt; if (++frames === 40) { if (slow / 40 > 21 && share > .4) { share *= .8; falls++; } else if (slow / 40 < 18 && share < 1 && falls < 4) share = Math.min(1, share * 1.25); slow = frames = 0; } }
      const d = Math.min(devicePixelRatio, 1.5) * share, w = Math.max(2, bounds.width * d | 0), h = Math.max(2, bounds.height * d | 0);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; sized(mirror, w >> 1 || 1, h >> 1 || 1, true); }
      const time = still ? 12 : ms / 1000, wide = w / h;
      // Left alone, the sun goes its own slow way
      if (!still && ms - held > 9000) { const a = time / 14; goal = [Math.cos(a) * wide * .55 + wide * .2, .22 + Math.sin(a) * .42]; }
      const pace = still ? 1 : 1 - Math.exp(-dt / 160); now = now.map((v, i) => v + (goal[i] - v) * pace);
      const sway = still ? 0 : Math.sin(time / 17) * 5, eye = [128 + sway, WATER + 9.5, 7], look = [-sway * .012, .035, 1];
      const norm = v => { const l = Math.hypot(...v); return v.map(x => x / l); }, cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
      const f = norm(look), r = norm(cross([0, 1, 0], f)), up = cross(f, r);
      const sun = norm([0, 1, 2].map(i => r[i] * now[0] + up[i] * now[1] + f[i] * zoom));
      const use = (name, sw, sh, flip) => {
        const { program, at } = made[name]; gl.useProgram(program);
        gl.uniform2f(at.size, sw, sh); gl.uniform3fv(at.eye, eye); gl.uniform3fv(at.sun, sun); gl.uniformMatrix3fv(at.cam, false, [...r, ...up, ...f]);
        gl.uniform1f(at.time, time); gl.uniform1f(at.zoom, zoom); gl.uniform1f(at.flip, flip);
      };
      const full = () => { gl.bindVertexArray(none); gl.drawArrays(gl.TRIANGLES, 0, 3); };
      const empty = (unit, on) => { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, on ? null : (unit === 2 ? shadow : mirror).t); };
      if (sun[1] > 0 && Math.hypot(sun[0] - shaded[0], sun[1] - shaded[1], sun[2] - shaded[2]) > .002) {
        shaded = sun; empty(2, true); gl.bindFramebuffer(gl.FRAMEBUFFER, shadow.f); gl.viewport(0, 0, N * 2, N * 2); gl.disable(gl.DEPTH_TEST); use('shade', N * 2, N * 2, 0); full(); empty(2, false);
      }
      gl.enable(gl.DEPTH_TEST);
      const scene = (into, sw, sh, flip) => {
        gl.bindFramebuffer(gl.FRAMEBUFFER, into); gl.viewport(0, 0, sw, sh); gl.clear(gl.DEPTH_BUFFER_BIT);
        gl.frontFace(flip ? gl.CCW : gl.CW); use('land', sw, sh, flip); gl.bindVertexArray(box); gl.drawArrays(gl.TRIANGLES, 0, count);
        gl.disable(gl.CULL_FACE);
        if (!flip) { use('water', sw, sh, 0); gl.bindVertexArray(none); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); }
        use('sky', sw, sh, flip); full(); gl.enable(gl.CULL_FACE);
      };
      empty(3, true); scene(mirror.f, w >> 1 || 1, h >> 1 || 1, 1); empty(3, false); scene(null, w, h, 0);
      if (!still) next();
    }
  }
}
}
