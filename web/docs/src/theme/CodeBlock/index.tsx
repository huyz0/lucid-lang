import React from "react";
import CodeBlock from "@theme-original/CodeBlock";
import type { Props } from "@theme/CodeBlock";
import useBaseUrl from "@docusaurus/useBaseUrl";
import { studioHash } from "../../studio-link";

export default function QedoCodeBlock(props: Props) {
  const studio = useBaseUrl("/studio/");
  const { children, className, title } = props;
  const language = props.language ?? /language-(\w+)/.exec(className ?? "")?.[1];
  const named =
    typeof title === "string" ? title : /title="([^"]+)"/.exec(props.metastring ?? "")?.[1];
  const hash =
    language === "qedo" && typeof children === "string" ? studioHash(children, named) : null;
  if (!hash) return <CodeBlock {...props} />;
  return (
    <div className="qedoModel">
      <CodeBlock {...props} />
      <a className="openStudio" href={studio + hash} target="_blank" rel="noopener">
        Open in Studio
      </a>
    </div>
  );
}
