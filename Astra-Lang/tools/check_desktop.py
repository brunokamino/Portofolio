"""Exercise real Tk widgets in a temporary display. No automation hooks in the VM."""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as root:
    work = Path(root)
    shell = shutil.which("tclsh")
    wrapper = work / "tclsh"
    wrapper.write_text(f'#!/bin/sh\necho start >> starts\ncat driver.tcl - | "{shell}"\n')
    wrapper.chmod(0o755)
    (work / "driver.tcl").write_text(r"""
proc submit {} {
    if {![winfo exists .body.actions.ok]} {after 20 submit; return}
    .body.c.f.w2 insert end { [literal] $name}
    .body.c.f.w4 current 1
    .body.c.f.w5 invoke
    .body.c.f.w7.search insert end "sul"
    filterRows .body.c.f.w7
    if {[.body.c.f.w7.grid children {}] ne "1"} {exit 9}
    .body.c.f.w7.grid selection set 1
    .body.actions.ok invoke
    after 100 cancel
}
proc cancel {} {
    if {![winfo exists .body.actions.cancel]} {after 20 cancel; return}
    .body.actions.cancel invoke
}
after 150 submit
""")
    (work / "main.astra").write_text(r'''
import astraui as ui
v = ui.form("Teste", [
    ui.label("Início"),
    ui.input("nome", "Nome", "Ação"),
    ui.text("obs", "Notas", "a\nb"),
    ui.select("tipo", "Tipo", ["A", "B"]),
    ui.check("ativo", "Ativo"),
    ui.password("pwd", "Senha"),
    ui.table("linha", "Tabela", ["Região", "Valor"], [["Norte", 10], ["Sul", 20]])
])
print(v["linha"])
print(v["nome"], v["tipo"], v["ativo"], len(v["pwd"]), len(v["obs"]))
print(ui.ask("Cancelar", "Texto"))
''', encoding="utf-8")
    env = dict(os.environ, PATH=str(work) + os.pathsep + os.environ["PATH"])
    run = subprocess.run([exe, "run", "main.astra", "--gui"], cwd=work, env=env,
                         stdout=subprocess.PIPE, timeout=15, check=True)
    assert run.stdout.decode() == "1\nAção [literal] $name B True 0 3\nNone\n", run.stdout
    assert (work / "starts").read_text() == "start\n"
    print("PASS Tk: controls, Unicode, literal input, cancel and session reuse")
