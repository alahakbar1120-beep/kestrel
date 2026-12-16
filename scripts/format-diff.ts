// @tool name: format-diff
// @description: Formats git diff output for display

async function main() {
  let input = "";
  process.stdin.setEncoding("utf8");
  for await (const chunk of process.stdin) input += chunk;
  let args: any = {};
  try { if (input.trim()) args = JSON.parse(input); } catch {}
  const diff: string = (args.diff ?? args.text ?? "").toString();
  const lines = diff.split(/\n/);
  const out: string[] = [];
  for (const line of lines) {
    if (line.startsWith("diff --git")) out.push(`\n${line}`);
    else if (line.startsWith("+") && !line.startsWith("+++")) out.push(`+ ${line.slice(1)}`);
    else if (line.startsWith("-") && !line.startsWith("---")) out.push(`- ${line.slice(1)}`);
    else out.push(line);
  }
  process.stdout.write(JSON.stringify({ output: out.join("\n") }));
}

main().catch((e) => {
  process.stdout.write(JSON.stringify({ error: String(e) }));
  process.exit(1);
});
