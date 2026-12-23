const args = process.argv.slice(2);
export function arg(name, fallback) {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
}

export function captureConsole(errors) {
  return (m) => {
    if (m.type() === "error") errors.push(`console: ${m.text()}`);
  };
}
