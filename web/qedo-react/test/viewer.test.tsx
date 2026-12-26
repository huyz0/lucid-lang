// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QedoViewer, ResultsList, SequenceDiagram, TraceTimeline } from "../src/index";
import { fixture } from "./fixtures";

afterEach(cleanup);

const stepText = () => screen.getByText(/^\d+\. /, { selector: "span[aria-live]" }).textContent;
const tab = (name: string) => screen.getByRole("tab", { name });

describe("QedoViewer", () => {
  it("opens on the first failure and moves through its steps", () => {
    render(<QedoViewer doc={fixture("transfer")} />);
    expect(screen.getByRole("heading").textContent).toBe("Two transfers");
    expect(screen.getByText("15 states")).toBeTruthy();
    expect(stepText()).toBe("0. initial state");
    fireEvent.click(screen.getByLabelText("Next step"));
    expect(stepText()).toBe("1. Transfer[1] ran step start");
    fireEvent.click(screen.getByLabelText("Last step"));
    expect(stepText()).toBe("6. Transfer[2] ran step write");
    fireEvent.click(screen.getByLabelText("Next step"));
    expect(stepText()).toBe("6. Transfer[2] ran step write");
    fireEvent.click(screen.getByLabelText("Previous step"));
    expect(stepText()).toBe("5. Transfer[2] ran step read_bob");
    fireEvent.click(screen.getByLabelText("First step"));
    fireEvent.click(screen.getByLabelText("Previous step"));
    expect(stepText()).toBe("0. initial state");
    fireEvent.change(screen.getByLabelText("Step"), { target: { value: "3" } });
    expect(stepText()).toBe("3. Transfer[1] ran step read_bob");
  });

  it("goes to the step that its owner asks for", () => {
    const doc = fixture("transfer");
    const { rerender } = render(<QedoViewer doc={doc} step={2} />);
    expect(stepText()).toMatch(/^2\./);
    fireEvent.click(screen.getByLabelText("Next step"));
    expect(stepText()).toMatch(/^3\./);
    rerender(<QedoViewer doc={doc} step={5} />);
    expect(stepText()).toMatch(/^5\./);
    fireEvent.click(tab("Timeline"));
    // The same step of another run.
    fireEvent.click(screen.getByLabelText("First step"));
    rerender(<QedoViewer doc={{ ...doc }} step={5} />);
    expect(stepText()).toMatch(/^5\./);
    expect(tab("Timeline").getAttribute("aria-selected")).toBe("true");
  });

  it("follows the arrow keys", () => {
    const { container } = render(<QedoViewer doc={fixture("transfer")} />);
    const root = container.firstElementChild!;
    fireEvent.keyDown(root, { key: "ArrowRight" });
    fireEvent.keyDown(root, { key: "ArrowRight" });
    expect(stepText()).toMatch(/^2\./);
    fireEvent.keyDown(root, { key: "ArrowLeft" });
    expect(stepText()).toMatch(/^1\./);
    fireEvent.keyDown(root, { key: "End" });
    expect(stepText()).toMatch(/^6\./);
    fireEvent.keyDown(root, { key: "Home" });
    expect(stepText()).toMatch(/^0\./);
    fireEvent.keyDown(root, { key: "x" });
    expect(stepText()).toMatch(/^0\./);
  });

  it("shows each tab and links steps between them", () => {
    const { container } = render(<QedoViewer doc={fixture("request_reply")} />);
    for (const name of ["State", "Timeline", "Sequence", "State graph", "Model"]) {
      fireEvent.click(tab(name));
      expect(tab(name).getAttribute("aria-selected")).toBe("true");
      expect(container.querySelector("svg")).not.toBeNull();
    }
    fireEvent.click(tab("Timeline"));
    const columns = container.querySelectorAll("svg g[style]");
    fireEvent.click(columns[4]);
    expect(stepText()).toMatch(/^4\. Server received/);
    fireEvent.click(tab("Sequence"));
    fireEvent.click(container.querySelectorAll("svg g[style]")[1]);
    expect(stepText()).toMatch(/^2\. /);
    fireEvent.click(screen.getByLabelText("Last step"));
    expect(stepText()).toContain("(back to step 5; repeats forever)");
  });

  it("switches results and disables those without a trace", () => {
    render(<QedoViewer doc={fixture("request_reply")} tab="timeline" />);
    const buttons = screen.getAllByRole("button", { pressed: false }).concat(screen.getAllByRole("button", { pressed: true }));
    const noTrace = buttons.find((b) => b.textContent?.startsWith("✓no runtime errors"))!;
    expect((noTrace as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByLabelText("Next step"));
    fireEvent.click(screen.getByText("no deadlock"));
    expect(stepText()).toBe("0. initial state");
    fireEvent.click(screen.getByLabelText("Last step"));
    expect(stepText()).toBe("4. lose a message from net");
  });

  it("plays the trace and stops at the end", () => {
    vi.useFakeTimers();
    try {
      render(<QedoViewer doc={fixture("crossing")} playInterval={100} />);
      fireEvent.click(screen.getByLabelText("Play"));
      act(() => vi.advanceTimersByTime(100));
      expect(stepText()).toMatch(/^1\./);
      act(() => vi.advanceTimersByTime(500));
      expect(stepText()).toMatch(/^2\./);
      expect(screen.getByLabelText("Play")).toBeTruthy();
      // Play again from the end starts over.
      fireEvent.click(screen.getByLabelText("Play"));
      expect(stepText()).toMatch(/^0\./);
      fireEvent.click(screen.getByLabelText("Pause"));
      act(() => vi.advanceTimersByTime(500));
      expect(stepText()).toMatch(/^0\./);
    } finally {
      vi.useRealTimers();
    }
  });

  it("picks a model of a sweep", () => {
    render(<QedoViewer doc={fixture("sweep_int")} />);
    const select = screen.getByRole("combobox") as HTMLSelectElement;
    expect(select.options).toHaveLength(2);
    fireEvent.change(select, { target: { value: "1" } });
    expect(select.value).toBe("1");
  });

  it("disables trace tabs when everything holds", () => {
    render(<QedoViewer doc={fixture("peterson")} tab="timeline" />);
    expect((tab("Timeline") as HTMLButtonElement).disabled).toBe(true);
    expect(tab("Model").getAttribute("aria-selected")).toBe("true");
    expect((tab("State graph") as HTMLButtonElement).disabled).toBe(false);
    expect(screen.queryByLabelText("Step")).toBeNull();
  });

  it("shows notes, model errors and syntax errors", () => {
    const unsupported = fixture("faults");
    render(<QedoViewer doc={unsupported} />);
    expect(screen.getByText(unsupported.models[0].check.notes[0])).toBeTruthy();
    cleanup();
    const bad = fixture("bad_init");
    render(<QedoViewer doc={bad} />);
    expect(screen.getByText(bad.models[0].check.error!)).toBeTruthy();
    cleanup();
    render(<QedoViewer doc={fixture("errors_types")} />);
    expect(screen.getByText("The model has errors")).toBeTruthy();
    cleanup();
    render(<QedoViewer doc={{ version: 1, models: [] }} />);
    expect(screen.getByText(/no models/)).toBeTruthy();
  });

  it("says at the end of a deadlock what each one waits for", () => {
    const doc = fixture("request_reply");
    const at = doc.models[0].check.results.findIndex((r) => r.trace?.waiting !== undefined);
    const { waiting } = doc.models[0].check.results[at].trace!;
    render(<QedoViewer doc={doc} />);
    fireEvent.click(screen.getByRole("button", { name: /no deadlock/ }));
    const list = () => screen.queryByRole("list", { name: "What each one waits for" });
    expect(list()).toBeNull();
    fireEvent.click(screen.getByLabelText("Last step"));
    expect([...list()!.children].map((line) => line.textContent)).toEqual(waiting);
    expect(waiting!.length).toBeGreaterThan(0);
  });

  it("says at the end of a run that repeats what nothing forces", () => {
    const doc = fixture("liveness");
    const result = doc.models[0].check.results.find((r) => r.trace?.waiting !== undefined)!;
    render(<QedoViewer doc={doc} />);
    fireEvent.click(screen.getByRole("button", { name: new RegExp(result.name) }));
    fireEvent.click(screen.getByLabelText("Last step"));
    const list = screen.getByRole("list", { name: "What nothing forces" });
    expect([...list.children].map((line) => line.textContent)).toEqual(result.trace!.waiting);
  });

  it("marks an incomplete check", () => {
    render(<QedoViewer doc={fixture("limits")} />);
    expect(screen.getByText(/states \(incomplete\)/)).toBeTruthy();
  });
});

describe("clickable views", () => {
  it("report the clicked step", () => {
    const m = fixture("transfer").models[0];
    const trace = m.check.results[0].trace!;
    const picked: number[] = [];
    const { container } = render(
      <div>
        <TraceTimeline model={m} trace={trace} selected={2} onSelect={(i) => picked.push(i)} />
        <SequenceDiagram model={m} trace={trace} selected={2} onSelect={(i) => picked.push(i)} />
        <ResultsList model={m} />
      </div>,
    );
    const groups = container.querySelectorAll("svg g[style]");
    fireEvent.click(groups[0]);
    fireEvent.click(groups[7 + 2]);
    expect(picked).toEqual([0, 3]);
    // Without onSelect the results list cannot be picked from.
    for (const b of screen.getAllByRole("button")) expect((b as HTMLButtonElement).disabled).toBe(true);
  });
});
