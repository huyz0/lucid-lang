import React from "react";
import Layout from "@theme/Layout";
import Link from "@docusaurus/Link";
import CodeBlock from "@theme/CodeBlock";
import useBaseUrl from "@docusaurus/useBaseUrl";
import styles from "./index.module.css";

const model = `model "Two transfers"

var alice: 0..100 = 50
var bob: 0..100 = 50

actor Transfer count 2:
    var a: 0..100 = 0
    var b: 0..100 = 0
    process:
        a = alice
        then read_bob
        b = bob
        then write
        alice = a - 10
        bob = b + 10

expect "money is conserved": always alice + bob == 100`;

const run = [
  ["Transfer 1", "reads alice = 50"],
  ["Transfer 2", "reads alice = 50"],
  ["Transfer 1", "reads bob = 50"],
  ["Transfer 1", "writes alice = 40, bob = 60"],
  ["Transfer 2", "reads bob = 60"],
  ["Transfer 2", "writes alice = 40, bob = 70"],
];

const uses = [
  [
    "Learn the language",
    "It reads like Python. Actions, actors and rules fit on a page.",
    "/docs/language/",
  ],
  [
    "Start from an example",
    "Locks, lost messages, two-phase commit and more, ready to change.",
    "/docs/examples/",
  ],
  [
    "Check your own code",
    "Compare logs and tests from Rust, Go, Java, Kotlin or TypeScript with the model.",
    "/docs/real-code/",
  ],
] as const;

export default function Home() {
  const studio = useBaseUrl("/studio/");
  return (
    <Layout description="Qedo is a modeling language that checks every way a system can run and shows the shortest run that breaks a rule.">
      <main className={styles.main}>
        <section className={styles.hero}>
          <h1>Find the bug that only happens sometimes</h1>
          <p>
            Describe how your system behaves. Qedo tries every order in which things can happen and
            shows you the shortest run that breaks a rule.
          </p>
          <div className={styles.actions}>
            <Link className="button button--primary button--lg" to="/docs/getting-started/">
              Get started
            </Link>
            <a className="button button--secondary button--lg" href={studio}>
              Open Studio
            </a>
          </div>
        </section>
        <section className={styles.demo}>
          <CodeBlock language="qedo" title="two-transfers.qed">
            {model}
          </CodeBlock>
          <div className={styles.run}>
            <h2>Two transfers, one lost update</h2>
            <p>Each transfer moves 10 from Alice to Bob. This order creates money:</p>
            <ol>
              {run.map(([who, what], i) => (
                <li key={i}>
                  <b>{who}</b> {what}
                </li>
              ))}
            </ol>
            <p className={styles.verdict}>
              “money is conserved” fails after 6 steps: 40 + 70 = 110
            </p>
          </div>
        </section>
        <nav className={styles.uses} aria-label="Where to go next">
          {uses.map(([title, text, to]) => (
            <Link key={to} to={to}>
              <b>{title}</b>
              <span>{text}</span>
            </Link>
          ))}
        </nav>
      </main>
    </Layout>
  );
}
