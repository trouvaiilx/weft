import { Component, type ReactNode } from "react";
import { useAppWindow } from "../useAppWindow";
import { WindowControls } from "./WindowControls";

/**
 * What the window shows when drawing it failed. React then takes everything off
 * the page, and the window has no frame of its own, so without this there would
 * be nothing left to read, press or close.
 *
 * Reloading starts at the home page, so a document that cannot be drawn does
 * not bring this back at once.
 */
export class CrashScreen extends Component<{ children: ReactNode }, { problem: string | null }> {
  state = { problem: null };

  static getDerivedStateFromError(error: unknown) {
    return { problem: String(error) };
  }

  render() {
    const { problem } = this.state;
    return problem === null ? this.props.children : <Crash problem={problem} />;
  }
}

function Crash({ problem }: { problem: string }) {
  const appWindow = useAppWindow(() => {});
  return (
    <>
      <div className="crash-drag" data-tauri-drag-region="" />
      <WindowControls {...appWindow} />
      <main className="crash" role="alert">
        <h1>Weft ran into a problem</h1>
        <p>Your documents are still on this computer.</p>
        <button
          type="button"
          className="btn btn-primary"
          autoFocus
          onClick={() => window.location.reload()}
        >
          Reload
        </button>
        <code>{problem}</code>
      </main>
    </>
  );
}
