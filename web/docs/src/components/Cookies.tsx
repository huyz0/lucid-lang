import React from "react";
import styles from "./Cookies.module.css";

function Cookie({ x, y }: { x: number; y: number }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <circle r="9" className={styles.cookie} />
      <circle cx="-3" cy="-3" r="1.6" className={styles.chip} />
      <circle cx="3.5" cy="-1" r="1.6" className={styles.chip} />
      <circle cx="-0.5" cy="4" r="1.6" className={styles.chip} />
    </g>
  );
}

const places = [
  [21, 61],
  [41, 61],
  [31, 44],
] as const;

/** A jar with up to three cookies. The text beside it says how many. */
export function Jar({ cookies }: { cookies: 0 | 1 | 2 | 3 }) {
  return (
    <svg viewBox="0 0 62 78" className={styles.jar} aria-hidden="true">
      <rect x="13" y="4" width="36" height="9" rx="3" className={styles.lid} />
      <rect x="6" y="15" width="50" height="59" rx="11" className={styles.glass} />
      {places.slice(0, cookies).map(([x, y]) => (
        <Cookie key={`${x} ${y}`} x={x} y={y} />
      ))}
    </svg>
  );
}

/** Every state of the finished cookie jar, and the steps between them. */
export function JarStates() {
  return (
    <figure className={styles.figure}>
      <ol className={styles.states}>
        {([3, 2, 1, 0] as const).map((cookies) => (
          <li key={cookies}>
            <Jar cookies={cookies} />
            <code>cookies = {cookies}</code>
            <span className={styles.step}>{cookies ? "Eat →" : "Bake ↩ back to 3"}</span>
          </li>
        ))}
      </ol>
      <figcaption>Everything that can ever happen to this jar.</figcaption>
    </figure>
  );
}

const parts = [
  ["What it remembers", "var", "How many cookies are in the jar, and how many each child has."],
  ["What can happen", "action", "Ana takes a cookie. Ben takes a cookie. A new day starts."],
  ["What must be true", "expect", "No cookie goes missing."],
] as const;

/** The three parts of a model, each with the word that starts it. */
export function ModelParts() {
  return (
    <ul className={styles.parts}>
      {parts.map(([title, word, text]) => (
        <li key={word}>
          <b>{title}</b>
          <code>{word}</code>
          <span>{text}</span>
        </li>
      ))}
    </ul>
  );
}
