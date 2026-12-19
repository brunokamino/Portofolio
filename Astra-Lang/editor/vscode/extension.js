const vscode = require("vscode");
const path = require("node:path");

exports.activate = function (context) {
  for (const command of ["run", "profile", "check", "compile", "test"]) {
    context.subscriptions.push(vscode.commands.registerCommand("astra." + command, async () => {
      const doc = vscode.window.activeTextEditor?.document;
      if (!vscode.workspace.isTrusted || doc?.languageId !== "astra" || doc.uri.scheme !== "file") {
        return vscode.window.showWarningMessage("Abra um arquivo .astra em um projeto confiável.");
      }
      if (doc.isDirty && !(await doc.save())) return;
      const bin = vscode.workspace.getConfiguration("astra", doc.uri).get("executable");
      const args = command === "test" ? ["test"] : [command === "compile" ? "build" : command, doc.fileName];
      const run = new vscode.ProcessExecution(bin, args, {cwd: path.dirname(doc.fileName)});
      const task = new vscode.Task({type: "astra", command}, vscode.TaskScope.Workspace, command, "Astra", run);
      await vscode.tasks.executeTask(task);
    }));
  }
};
