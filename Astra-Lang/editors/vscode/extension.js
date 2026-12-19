const vscode = require("vscode");
const { spawn } = require("node:child_process");

exports.activate = function (context) {
  if (!vscode.workspace.isTrusted) return;
  const diagnostics = vscode.languages.createDiagnosticCollection("astra");
  const executable = vscode.workspace.getConfiguration("astra").get("executable");
  const child = spawn(executable, ["lsp"], { stdio: ["pipe", "pipe", "inherit"] });
  let buffer = Buffer.alloc(0);
  let ready = false;
  function send(method, params, id) {
    if (!child.stdin.writable) return;
    const data = JSON.stringify({ jsonrpc: "2.0", method, params, id });
    child.stdin.write("Content-Length: " + Buffer.byteLength(data) + "\r\n\r\n" + data);
  }
  function update(doc, open = false) {
    if (!ready || doc.languageId !== "astra") return;
    const textDocument = { uri: doc.uri.toString(), version: doc.version };
    if (open) {
      send("textDocument/didOpen", { textDocument: { ...textDocument, languageId: "astra", text: doc.getText() } });
    } else {
      send("textDocument/didChange", { textDocument, contentChanges: [{ text: doc.getText() }] });
    }
  }
  function receive(message) {
    if (message.id === 1 && message.result) {
      ready = true;
      send("initialized", {});
      vscode.workspace.textDocuments.forEach(doc => update(doc, true));
    }
    if (message.method === "textDocument/publishDiagnostics") {
      const { uri, diagnostics: items } = message.params;
      diagnostics.set(vscode.Uri.parse(uri), items.map(item => {
        const { start, end } = item.range;
        return new vscode.Diagnostic(new vscode.Range(start.line, start.character, end.line, end.character), item.message);
      }));
    }
  }
  child.stdout.on("data", data => {
    buffer = Buffer.concat([buffer, data]);
    while (true) {
      const split = buffer.indexOf("\r\n\r\n");
      if (split < 0) break;
      const match = /Content-Length: *(\d+)/i.exec(buffer.subarray(0, split).toString());
      if (!match) return child.kill();
      const end = split + 4 + Number(match[1]);
      if (buffer.length < end) break;
      receive(JSON.parse(buffer.subarray(split + 4, end).toString()));
      buffer = buffer.subarray(end);
    }
  });
  child.on("error", e => vscode.window.showErrorMessage("Astra LSP: " + e.message));
  child.stdin.on("error", () => { ready = false; });
  child.on("exit", () => { ready = false; diagnostics.clear(); });
  context.subscriptions.push(diagnostics,
    vscode.workspace.onDidOpenTextDocument(doc => update(doc, true)),
    vscode.workspace.onDidChangeTextDocument(event => update(event.document)),
    vscode.workspace.onDidCloseTextDocument(doc => {
      if (doc.languageId === "astra") diagnostics.delete(doc.uri);
    }),
    { dispose() { child.kill(); } });
  send("initialize", { processId: process.pid, rootUri: null, capabilities: {} }, 1);
};
