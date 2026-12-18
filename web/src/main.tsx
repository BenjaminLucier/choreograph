import { render } from "@solidjs/web";
import { Console } from "./router";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");
root.replaceChildren();
render(() => <Console />, root);
