import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-sans-condensed/500.css";
import "@fontsource/ibm-plex-sans-condensed/600.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "@xterm/xterm/css/xterm.css";
import "./styles.css";
import { render } from "solid-js/web";
import App from "./App";

// `?demo=<scene>` swaps in a fake backend with sample data (used for README screenshots).
const demo = new URLSearchParams(location.search).get("demo");
if (demo) {
  const m = await import("./demo/mock");
  m.install();
  render(() => <App />, document.getElementById("root")!);
  m.play(demo);
} else {
  render(() => <App />, document.getElementById("root")!);
}
