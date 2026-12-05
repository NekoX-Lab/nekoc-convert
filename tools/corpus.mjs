// 批量跑转换与行为校验，统计能转、转后行为一致的比例。
// 用法：node tools/corpus.mjs <样例目录> [帧数=300]
// 每个 .bcm：K4→N，校验；再 N→K4，校验与原作一致。结果写到 target/corpus-report.json。
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { spawnSync } from "node:child_process";

const [dir, framesArg] = process.argv.slice(2);
if (!dir) { console.error("用法：node tools/corpus.mjs <样例目录> [帧数]"); process.exit(2); }
const frames = framesArg || "300";
const exe = path.resolve("target/release/kconv" + (process.platform === "win32" ? ".exe" : ""));
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "kconv-"));
const run = args => {
  const r = spawnSync(exe, args, { encoding: "utf8", timeout: 120000 });
  let json = null;
  try { json = JSON.parse(r.stdout); } catch {}
  return { ok: r.status === 0, json, err: (r.stderr || "").trim().split("\n").slice(-1)[0] };
};
const results = [];
const files = fs.readdirSync(dir).filter(f => f.endsWith(".bcm")).sort();
for (const f of files) {
  const src = path.join(dir, f), n = path.join(tmp, f + ".bcmkn"), back = path.join(tmp, f + ".back.bcm");
  const row = { file: f };
  const toN = run(["to-n", src, "-o", n, "--verify-frames", frames]);
  if (!toN.ok) { row.toN = "fail"; row.error = toN.err; results.push(row); continue; }
  row.toN = toN.json?.verify?.same ? "same" : "differs";
  if (row.toN === "differs") row.toNDiff = toN.json?.verify;
  const to4 = run(["to-4", n, "-o", back]);
  if (!to4.ok) { row.to4 = "fail"; row.error4 = to4.err; results.push(row); continue; }
  const v = run(["verify", src, back, "--frames", frames]);
  row.to4 = v.json?.same ? "same" : v.json ? "differs" : "fail";
  if (row.to4 !== "same") row.to4Diff = v.json || v.err;
  results.push(row);
}
const count = (k, v) => results.filter(r => r[k] === v).length;
const summary = {
  total: results.length,
  toN: { same: count("toN", "same"), differs: count("toN", "differs"), fail: count("toN", "fail") },
  roundTrip: { same: count("to4", "same"), differs: count("to4", "differs"), fail: count("to4", "fail") },
};
fs.mkdirSync("target", { recursive: true });
fs.writeFileSync("target/corpus-report.json", JSON.stringify({ summary, results }, null, 2));
fs.rmSync(tmp, { recursive: true, force: true });
console.log(JSON.stringify(summary, null, 2));
