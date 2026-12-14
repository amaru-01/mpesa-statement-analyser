import init, { analyse_statement, default_rules, report_css } from "./pkg/mpesa_web.js";

const $ = (id) => document.getElementById(id);
const status = (msg, bad = false) => {
  $("status").textContent = msg;
  $("status").className = bad ? "bad" : "";
};

let pdfBytes = null;
let lastOutcome = null;

await init();
$("report-css").textContent = report_css();
$("rules").value = default_rules();
$("reset-rules").onclick = () => ($("rules").value = default_rules());

function setFile(name, bytes) {
  pdfBytes = bytes;
  $("drop-title").textContent = name;
  $("drop-sub").textContent = "Ready. Click to choose a different file.";
  $("go").disabled = false;
  status("");
}

async function takeFile(file) {
  if (!file) return;
  setFile(file.name, new Uint8Array(await file.arrayBuffer()));
  $("pw").focus();
}

$("file").addEventListener("change", (e) => takeFile(e.target.files[0]));
const drop = $("drop");
drop.addEventListener("keydown", (e) => {
  if (e.key === "Enter" || e.key === " ") { e.preventDefault(); $("file").click(); }
});
for (const t of ["dragenter", "dragover"]) {
  drop.addEventListener(t, (e) => { e.preventDefault(); drop.classList.add("over"); });
}
for (const t of ["dragleave", "drop"]) {
  drop.addEventListener(t, (e) => { e.preventDefault(); drop.classList.remove("over"); });
}
drop.addEventListener("drop", (e) => takeFile(e.dataTransfer.files[0]));

function analyse(password) {
  status("Analysing…");
  // Let the browser paint the message before the (synchronous) work starts.
  setTimeout(() => {
    const out = analyse_statement(pdfBytes, password, $("rules").value);
    const s = out.status();
    if (s === "ok") {
      lastOutcome = out;
      $("results").innerHTML = out.report_html();
      $("downloads").hidden = false;
      $("pw").value = "";
      status("Done. Nothing left this browser tab.");
      $("results").scrollIntoView({ behavior: "smooth" });
    } else {
      $("results").textContent = "";
      $("downloads").hidden = true;
      status(out.message(), true);
      if (s === "needs_password") $("pw").focus();
    }
  }, 30);
}

$("go").onclick = () => analyse($("pw").value);
$("pw").addEventListener("keydown", (e) => { if (e.key === "Enter" && pdfBytes) analyse($("pw").value); });

$("sample").onclick = async () => {
  try {
    const r = await fetch("sample/synthetic_statement.pdf");
    setFile("sample statement (fake data)", new Uint8Array(await r.arrayBuffer()));
    analyse("test1234");
  } catch {
    status("Could not load the sample.", true);
  }
};

for (const b of document.querySelectorAll("[data-csv]")) {
  b.onclick = () => {
    if (!lastOutcome) return;
    const name = b.dataset.csv;
    const blob = new Blob([lastOutcome.csv(name)], { type: "text/csv" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
}

// Link to the demo: .../#sample
if (location.hash === "#sample") $("sample").click();
