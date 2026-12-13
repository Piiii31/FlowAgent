/** Whether text is a flow file: front matter at the top that names the format. */
export function looksLikeFlow(text: string): boolean {
  const front = /^\s*---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/.exec(text);
  return front !== null && /^flowagent:\s*\d/m.test(front[1]);
}
