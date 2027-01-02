// Vision's server. It does only what two computers can't do without one:
//
//   /here, /count      how many Launchers are open, of those whose players chose to be counted
//   /crash             crash reports players chose to send
//   /pov/...           Live POV: carries the question, the answer and where to connect to. The
//                      picture itself goes from player to player; only when they can't reach each
//                      other it passes through here, encrypted, for a few minutes.
//
// Nothing else of a player is kept. It runs on Cloudflare's free plan, which stops when it is used
// up and never costs anything, and its own limits are below that.
import { DurableObject } from "cloudflare:workers";

const MINUTE = 60_000;
/** A Launcher that said nothing for this long is gone. */
const WINDOW = 5 * MINUTE;
const CRASH = { bytes: 64 * 1024, perDay: 500, days: 30 };
const TOKEN = 12 * 60 * MINUTE;
const RELAY = { minutes: 10, bytes: 130e6, perDay: 60, perPlayer: 6 };

/** What Mojang signs players' certificates with (https://api.minecraftservices.com/publickeys).
 *  Mojang doesn't answer Cloudflare, so new ones have to be put here by hand. */
const MOJANG = [
  "MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAylB4B6m5lz7jwrcFz6Fd/fnfUhcvlxsTSn5kIK/2aGG1C3kMy4VjhwlxF6BFUSnfxhNswPjh3ZitkBxEAFY25uzkJFRwHwVA9mdwjashXILtR6OqdLXXFVyUPIURLOSWqGNBtb08EN5fMnG8iFLgEJIBMxs9BvF3s3/FhuHyPKiVTZmXY0WY4ZyYqvoKR+XjaTRPPvBsDa4WI2u1zxXMeHlodT3lnCzVvyOYBLXL6CJgByuOxccJ8hnXfF9yY4F0aeL080Jz/3+EBNG8RO4ByhtBf4Ny8NQ6stWsjfeUIvH7bU/4zCYcYOq4WrInXHqS8qruDmIl7P5XXGcabuzQstPf/h2CRAUpP/PlHXcMlvewjmGU6MfDK+lifScNYwjPxRo4nKTGFZf/0aqHCh/EAsQyLKrOIYRE0lDG3bzBh8ogIMLAugsAfBb6M3mqCqKaTMAf/VAjh5FFJnjS+7bE+bZEV0qwax1CEoPPJL1fIQjOS8zj086gjpGRCtSy9+bTPTfTR/SJ+VUB5G2IeCItkNHpJX2ygojFZ9n5Fnj7R9ZnOM+L8nyIjPu3aePvtcrXlyLhH/hvOfIOjPxOlqW+O5QwSFP4OEcyLAUgDdUgyW36Z5mB285uKW/ighzZsOTevVUG2QwDItObIV6i8RCxFbN2oDHyPaO5j1tTaBNyVt8CAwEAAQ==",
  "MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAt4t9NPuu7cktclnaH7eZj0omkLcJHeLz5MKsyJEntHZ0INtuBjSSul3Pp3pBeJN8k3ADdcdBLUN90bcAi7WsQqTx3Ft363q3W7TbM8j2iTEdp/0uVspoRt/DP1tkaWFs/w2WwUv9jbVoBUzfUc4pSTIxRwdjmqjZQfvjwKNDbOx3IhP2H0WXodbISejPi1wBZqNW4m1rnZAXp/EpUguxA8mobCa4vUCBkyFDyXdl69/wUSJHyCPmgcMJ364OlAhIqtwVPShBZObvrK/f0BYk6ShJD3N7TFDatSYsIIdcTKRknaIm91s+EsMrdB9U4Yw+ZJ/pyCB4S3vk8zfDCnb0DWIxYH3/EMzaxl77djmTmMzi/JDITup5z3jfWtRZmrAhU2/+W5IO5hEpo3/bCS9PXIY5xb41Lmp2ZO8dXKtyD66Chchy0W129n8vPl2GIruOdrxsjZAHnneyAb9jm0uaGaphwnEnuecX/qgHY6ZMtayvLLsPst8PO6R1vufMy8WqjK+j7LnC1krL7CPDg0NEhyQTmw5l+NCNjSlvB1juM9V4PARg0bYCOkGXm7ydRCjSSH8CJXZpwnd5cBB5WKAX3KPzutRgMi/LFwNSMZzFuUyXaYOZPpD259yqph1LmGqegEdDriACVU+dVEONFMm8eIuBofe7ljmsAFKW9BINwK0CAwEAAQ==",
];

const json = (body, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", "cache-control": "no-store" } });
const no = (status, why) => json({ error: why }, status);

const text = new TextEncoder();
const hex = (bytes) => [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, "0")).join("");
const sha = async (what) => hex(await crypto.subtle.digest("SHA-256", text.encode(what)));
const random = (bytes) => hex(crypto.getRandomValues(new Uint8Array(bytes)));

async function key(env) {
  return crypto.subtle.importKey("raw", text.encode(env.SECRET), { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
}
const sign = async (env, what) => hex(await crypto.subtle.sign("HMAC", await key(env), text.encode(what)));
async function signed(env, what, by) {
  if (!/^[0-9a-f]{64}$/.test(by)) return false;
  const bytes = Uint8Array.from(by.match(/../g), (b) => parseInt(b, 16));
  return crypto.subtle.verify("HMAC", await key(env), bytes, text.encode(what));
}

/** Uses one of `most` a day; whether there was one left. */
async function spend(env, what, who, most) {
  const day = new Date().toISOString().slice(0, 10);
  const row = await env.DB.prepare(
    "INSERT INTO used (day, what, who) VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET times = times + 1 WHERE times < ?4 RETURNING times",
  ).bind(day, what, who, most).first();
  return row !== null;
}

/** Of whom a token is, when it is one of ours and not too old. */
async function known(request, env) {
  const [, token] = (request.headers.get("authorization") ?? "").match(/^Bearer (\S{1,300})$/) ?? [];
  const [who, until, by] = (token ?? "").split(".");
  if (!by || !(Number(until) > Date.now()) || !(await signed(env, `token.${who}.${until}`, by))) return null;
  return who;
}

let counted = { at: 0, count: 0 };

async function crash(request, env) {
  if (Number(request.headers.get("content-length") ?? CRASH.bytes + 1) > CRASH.bytes) return no(413, "too long");
  const body = await request.text();
  if (body.length > CRASH.bytes) return no(413, "too long");
  let sent;
  try {
    sent = JSON.parse(body);
  } catch {
    return no(400, "not a report");
  }
  const field = (name, most) => (typeof sent?.[name] === "string" && sent[name].length <= most ? sent[name] : null);
  const [version, system, part, report] = [field("version", 40), field("system", 80), field("part", 20), field("report", CRASH.bytes)];
  if (!version || !system || !["launcher", "client"].includes(part) || !report) return no(400, "not a report");
  if (!(await spend(env, "crash", "all", CRASH.perDay))) return no(429, "enough for today");
  const now = Date.now();
  await env.DB.prepare(
    "INSERT INTO crash (id, first, last, version, system, part, report) VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?6) ON CONFLICT DO UPDATE SET times = times + 1, last = ?2",
  ).bind(await sha(`${version}\n${part}\n${report}`), now, version, system, part, report).run();
  return json({ ok: true });
}

const unbase64 = (from) => Uint8Array.from(atob(from), (c) => c.charCodeAt(0));
async function rsa(der, hash, by, what) {
  const algorithm = { name: "RSASSA-PKCS1-v1_5", hash };
  return crypto.subtle.verify(algorithm.name, await crypto.subtle.importKey("spki", der, algorithm, false, ["verify"]), by, what);
}

/** A player shows who they are with the certificate Mojang gives each of them for the chat: it
 *  names them and their key, and only they can sign with that. No password or login comes here. */
async function login(request, env) {
  try {
    const { who, until, key, by, nonce, proof } = JSON.parse((await request.text()).slice(0, 8000));
    const [at, some, mac] = nonce.split("-");
    const age = Date.now() - Number(at);
    if (!/^[0-9a-f]{32}$/.test(who) || !Number.isSafeInteger(until)) return no(400, "not a login");
    if (!(age >= 0 && age < MINUTE) || !(await signed(env, `nonce.${at}-${some}`, mac))) return no(403, "too late");
    if (until < Date.now()) return no(403, "the certificate is over");
    const der = unbase64(key);
    const named = new Uint8Array(24 + der.length);
    named.set(who.match(/../g).map((b) => parseInt(b, 16)));
    new DataView(named.buffer).setBigInt64(16, BigInt(until));
    named.set(der, 24);
    let real = false;
    for (const mojang of env.MOJANG ? [env.MOJANG] : MOJANG) {
      real ||= await rsa(unbase64(mojang), "SHA-1", unbase64(by), named);
    }
    if (!real) return no(403, "not Mojang's certificate");
    if (!(await rsa(der, "SHA-256", unbase64(proof), text.encode(`Vision Live POV\n${nonce}`)))) return no(403, "not your certificate");
    const token = `${who}.${Date.now() + TOKEN}`;
    return json({ token: `${token}.${await sign(env, `token.${token}`)}` });
  } catch {
    return no(400, "not a login");
  }
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const at = `${request.method} ${url.pathname}`;
    const socket = request.headers.get("upgrade") === "websocket";
    const from = request.headers.get("cf-connecting-ip") ?? "";
    const often = async (limit, what) => !(await limit.limit({ key: `${what} ${from}` })).success;
    if (at === "GET /") return new Response("Vision's server. https://stl0o0.github.io/vision/\n");
    if (at === "GET /count") {
      if (Date.now() - counted.at > 30_000) {
        counted = { at: Date.now(), count: await env.HERE.getByName("here").count() };
      }
      return json({ count: counted.count });
    }
    if (at === "GET /here" && socket) {
      if (await often(env.FEW, "here")) return no(429, "too often");
      return env.HERE.getByName("here").fetch(request);
    }
    if (at === "POST /crash") {
      if (await often(env.FEW, "crash")) return no(429, "too often");
      return crash(request, env);
    }
    if (at === "GET /pov/nonce") {
      if (await often(env.SOME, "pov")) return no(429, "too often");
      const nonce = `${Date.now()}-${random(16)}`;
      return json({ nonce: `${nonce}-${await sign(env, `nonce.${nonce}`)}` });
    }
    if (at === "POST /pov/login") {
      if (await often(env.FEW, "login")) return no(429, "too often");
      return login(request, env);
    }
    if (at === "GET /pov/hub" && socket) {
      if (await often(env.SOME, "hub")) return no(429, "too often");
      const who = await known(request, env);
      if (!who) return no(401, "log in first");
      const to = new Request(request);
      to.headers.set("x-who", who);
      return env.HUB.getByName("hub").fetch(to);
    }
    if (at === "GET /pov/relay" && socket) {
      const who = await known(request, env);
      if (!who) return no(401, "log in first");
      const [id, side] = [url.searchParams.get("id") ?? "", url.searchParams.get("side") ?? ""];
      if (!/^[0-9a-f]{32}$/.test(id) || !["host", "guest"].includes(side)) return no(400, "not a session");
      // The one who shares pays for both.
      if (side === "host") {
        const day = new Date().toISOString().slice(0, 10);
        const mine = await spend(env, "relay", await sha(`${env.SECRET}${day}${who}`), RELAY.perPlayer);
        if (!mine || !(await spend(env, "relay", "all", RELAY.perDay))) return no(429, "enough for today");
      }
      return env.RELAY.getByName(id).fetch(request);
    }
    return no(404, "nothing here");
  },

  async scheduled(_, env) {
    await env.DB.batch([
      env.DB.prepare("DELETE FROM crash WHERE last < ?1").bind(Date.now() - CRASH.days * 24 * 60 * MINUTE),
      env.DB.prepare("DELETE FROM used WHERE day < ?1").bind(new Date().toISOString().slice(0, 10)),
    ]);
  },
};

/** One connection for each Launcher that is counted. It says nothing but "ping", and nothing of
 *  it is written down. */
export class Here extends DurableObject {
  constructor(state, env) {
    super(state, env);
    state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }
  fetch() {
    const [theirs, ours] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(ours);
    ours.serializeAttachment(Date.now());
    return new Response(null, { status: 101, webSocket: theirs });
  }
  count() {
    const now = Date.now();
    let count = 0;
    for (const socket of this.ctx.getWebSockets()) {
      const last = this.ctx.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? socket.deserializeAttachment();
      if (now - last < WINDOW) count++;
      else socket.close(1001, "quiet");
    }
    return count;
  }
  webSocketMessage(socket) {
    socket.close(1008, "only pings");
  }
  webSocketClose(socket, code) {
    socket.close(code === 1005 || code === 1006 ? 1000 : code);
  }
}

/** Carries short messages between two players who are both online. What can't be delivered is
 *  dropped without a word, so nobody learns here who is online. */
export class Hub extends DurableObject {
  constructor(state, env) {
    super(state, env);
    state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
    this.sent = new Map();
  }
  fetch(request) {
    const who = request.headers.get("x-who");
    // The newest game of a player is the one that is asked.
    for (const old of this.ctx.getWebSockets(who)) old.close(4000, "opened elsewhere");
    const [theirs, ours] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(ours, [who]);
    ours.serializeAttachment(who);
    return new Response(null, { status: 101, webSocket: theirs });
  }
  webSocketMessage(socket, message) {
    const who = socket.deserializeAttachment();
    const minute = Math.floor(Date.now() / MINUTE);
    const sent = this.sent.get(who);
    const many = sent?.minute === minute ? sent.many + 1 : 1;
    if (this.sent.size > 5000) this.sent.clear();
    this.sent.set(who, { minute, many });
    if (many > 40 || typeof message !== "string" || message.length > 4096) return;
    let say;
    try {
      say = JSON.parse(message);
    } catch {
      return;
    }
    if (!/^[0-9a-f]{32}$/.test(say?.to ?? "") || say.to === who) return;
    const out = JSON.stringify({ from: who, say: say.say });
    for (const to of this.ctx.getWebSockets(say.to)) to.send(out);
  }
  webSocketClose(socket, code) {
    socket.close(code === 1005 || code === 1006 ? 1000 : code);
  }
}

/** Passes one picture on, which it can't read, until its time or its size is over. */
export class Relay extends DurableObject {
  constructor(state, env) {
    super(state, env);
    this.bytes = 0;
    this.waiting = { host: [], guest: [] };
  }
  fetch(request) {
    const side = new URL(request.url).searchParams.get("side");
    if (this.ctx.getWebSockets(side).length) return no(409, "taken");
    const [theirs, ours] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(ours, [side]);
    ours.serializeAttachment(side);
    for (const message of this.waiting[side].splice(0)) ours.send(message);
    this.ctx.storage.setAlarm(Date.now() + RELAY.minutes * MINUTE);
    return new Response(null, { status: 101, webSocket: theirs });
  }
  webSocketMessage(socket, message) {
    const from = socket.deserializeAttachment();
    const to = from === "host" ? "guest" : "host";
    this.bytes += message.byteLength ?? message.length;
    if (this.bytes > RELAY.bytes) return this.end();
    const [other] = this.ctx.getWebSockets(to);
    if (other) other.send(message);
    // The first words of who came first.
    else if (this.waiting[to].length < 8 && (message.byteLength ?? 0) < 4096) this.waiting[to].push(message);
  }
  webSocketClose() {
    this.end();
  }
  async alarm() {
    this.end();
    await this.ctx.storage.deleteAll();
  }
  end() {
    for (const socket of this.ctx.getWebSockets()) socket.close(1000, "over");
  }
}
