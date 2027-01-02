// Tests of the server: `npx wrangler dev --port 8799` in this folder first (with SECRET=test in
// .dev.vars), then `node test.mjs`. `node test.mjs keys` once before makes a stand-in for Mojang's key.
import assert from "node:assert/strict";
import { createHmac, createPrivateKey, generateKeyPairSync, sign as signRsa } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
if (process.argv[2] === "keys") {
  const { publicKey, privateKey } = generateKeyPairSync("rsa", { modulusLength: 4096 });
  writeFileSync(".dev.key", privateKey.export({ type: "pkcs8", format: "pem" }));
  writeFileSync(".dev.vars", `SECRET=test\nMOJANG=${publicKey.export({ type: "spki", format: "der" }).toString("base64")}\n`);
  process.exit(0);
}
const base = process.argv[2] ?? "http://127.0.0.1:8799";
const ws = base.replace("http", "ws");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const token = (who, until = Date.now() + 60_000) => {
  const body = `${who}.${until}`;
  return `${body}.${createHmac("sha256", "test").update(`token.${body}`).digest("hex")}`;
};
const open = (path, auth) =>
  new Promise((done, fail) => {
    const socket = new WebSocket(ws + path, auth ? { headers: { authorization: `Bearer ${auth}` } } : undefined);
    socket.binaryType = "arraybuffer";
    socket.got = [];
    socket.onmessage = (m) => socket.got.push(m.data);
    socket.onopen = () => done(socket);
    socket.onerror = () => fail(new Error(`${path} refused`));
  });
const get = async (path) => (await fetch(base + path)).json();
const post = (path, body) => fetch(base + path, { method: "POST", body: JSON.stringify(body) });

// The count: 0 before anybody is there, and each that is open once. It is kept for half a minute.
if (process.argv[3] !== "quick") {
  const before = (await get("/count")).count;
  const [a, b] = [await open("/here"), await open("/here")];
  a.send("ping");
  await wait(300);
  assert.deepEqual(a.got, ["pong"]);
  await wait(31_000);
  assert.equal((await get("/count")).count, before + 2);
  a.close();
  b.close();
}

// Crash reports: only whole ones, the same one once.
const report = { version: "0.4.0", system: "Windows 11", part: "launcher", report: "it broke" };
assert.equal((await post("/crash", { ...report, part: "other" })).status, 400);
assert.equal((await post("/crash", { ...report, report: "x".repeat(70_000) })).status, 413);
assert.equal((await post("/crash", report)).status, 200);
assert.equal((await post("/crash", report)).status, 200);

// Live POV: nobody without a token of ours.
const [ann, bob, eve] = ["a", "b", "e"].map((c) => c.repeat(32));
await assert.rejects(open("/pov/hub"));
await assert.rejects(open("/pov/hub", token(ann, Date.now() - 1)));
await assert.rejects(open("/pov/hub", token(ann).replace(ann, bob)));
const [a, b, e] = await Promise.all([open("/pov/hub", token(ann)), open("/pov/hub", token(bob)), open("/pov/hub", token(eve))]);
a.send(JSON.stringify({ to: bob, say: { t: "ask" } }));
a.send(JSON.stringify({ to: "f".repeat(32), say: { t: "ask" } }));
a.send("nonsense");
await wait(500);
assert.deepEqual(b.got.map((m) => JSON.parse(m)), [{ from: ann, say: { t: "ask" } }]);
assert.deepEqual([a.got, e.got], [[], []]);
// Somebody who asks without an end is not heard for the rest of the minute.
for (let i = 0; i < 100; i++) e.send(JSON.stringify({ to: bob, say: i }));
await wait(800);
assert.ok(b.got.length <= 82, `${b.got.length}`);
// A second game of the same player takes over.
let closed = 0;
a.onclose = (c) => (closed = c.code);
const again = await open("/pov/hub", token(ann));
await wait(300);
assert.equal(closed, 4000);

// The relay: what one sends the other gets, also what was said before they came.
const id = "0123456789abcdef".repeat(2);
const host = await open(`/pov/relay?id=${id}&side=host`, token(bob));
host.send(new Uint8Array([1, 2, 3]));
await wait(200);
const guest = await open(`/pov/relay?id=${id}&side=guest`, token(ann));
await assert.rejects(open(`/pov/relay?id=${id}&side=guest`, token(eve)));
guest.send(new Uint8Array([4]));
const big = new Uint8Array(200_000).fill(7);
host.send(big);
await wait(500);
assert.deepEqual(guest.got.map((m) => m.byteLength), [3, 200_000]);
assert.deepEqual(host.got.map((m) => m.byteLength), [1]);
let over = false;
guest.onclose = () => (over = true);
host.close();
await wait(500);
assert.ok(over);

// A login with a certificate: Mojang's word for the key, and the key's for the login.
const mojang = createPrivateKey(readFileSync(new URL(".dev.key", import.meta.url)));
const pair = generateKeyPairSync("rsa", { modulusLength: 2048 });
const der = pair.publicKey.export({ type: "spki", format: "der" });
const certificate = (who, until) => {
  const head = Buffer.alloc(24);
  Buffer.from(who, "hex").copy(head);
  head.writeBigInt64BE(BigInt(until), 16);
  return { who, until, key: der.toString("base64"), by: signRsa("sha1", Buffer.concat([head, der]), mojang).toString("base64") };
};
const login = async (of, key = pair.privateKey, changed = {}) => {
  const { nonce } = await get("/pov/nonce");
  const proof = signRsa("sha256", Buffer.from(`Vision Live POV\n${nonce}`), key).toString("base64");
  return post("/pov/login", { ...of, nonce, proof, ...changed });
};
const good = certificate(eve, Date.now() + 60_000);
const came = await login(good);
assert.equal(came.status, 200);
(await open("/pov/hub", (await came.json()).token)).close();
assert.equal((await login({ ...good, who: bob })).status, 403);
assert.equal((await login(good, generateKeyPairSync("rsa", { modulusLength: 2048 }).privateKey)).status, 403);
assert.equal((await login(certificate(eve, Date.now() - 1))).status, 403);
assert.equal((await login(good, pair.privateKey, { nonce: `1-2-${"0".repeat(64)}` })).status, 403);
console.log("all fine");
process.exit(0);
