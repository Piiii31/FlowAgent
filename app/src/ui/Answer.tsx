import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

/* Text a model wrote. Nothing in it may load or run: HTML is dropped, pictures
   are not fetched, and links are words with their address beside them. */
const SAFE: Components = {
  a: ({ href, children }) => (
    <span className={href ? "answer-link" : undefined}>
      {children}
      {href && href !== [children].flat().join("") ? ` (${href})` : ""}
    </span>
  ),
  img: ({ src, alt }) => (
    <span>
      [picture: {alt || "no description"}]{typeof src === "string" && src ? ` (${src})` : ""}
    </span>
  ),
};

export function Answer({ text }: { text: string }) {
  return (
    <div className="answer selectable">
      <Markdown remarkPlugins={[remarkGfm]} skipHtml components={SAFE}>
        {text}
      </Markdown>
    </div>
  );
}
