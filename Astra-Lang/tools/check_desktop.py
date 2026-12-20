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
    after 100 tabs
}
proc tabs {} {
    set book .body.c.f.tabs
    if {![winfo exists $book]} {after 20 tabs; return}
    if {[llength [$book tabs]] != 2} {exit 10}
    if {[$book.p1.w1.hint cget -text] ne {Nome completo}} {exit 11}
    if {[$book.p1.w2.hint cget -foreground] ne "#125599"} {exit 12}
    if {[.body.c cget -width] != 540} {exit 13}
    $book.p1.w1 insert end "Marina"
    $book select 1
    update idletasks
    set w $book.p2.w3
    if {[$w.grid children {}] ne "0 1 2"} {exit 14}
    $w.grid selection set 2
    $w.nav.next invoke
    if {[$w.grid selection] ne ""} {exit 20}
    if {[$w.grid children {}] ne "3 4 5"} {exit 15}
    $w.nav.last invoke
    if {[$w.grid children {}] ne "9 10"} {exit 16}
    if {[$w.nav.next cget -state] ne "disabled"} {exit 21}
    $w.search insert end "zzz"
    if {[$w.grid children {}] ne ""} {exit 17}
    if {[$w.nav.info cget -text] eq ""} {exit 22}
    $w.search delete 0 end
    $w.search insert end "sUL"
    if {[$w.grid children {}] ne "1 3 5"} {exit 18}
    $w.nav.next invoke
    $w.grid selection set 9
    $book select 0
    if {[$book.p1.w1 get] ne "Marina"} {exit 19}
    .body.actions.ok invoke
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
ui.configure(width=690, page_size=8, placeholder="Dica", hint_color="#125599")
base = ui.input("nome", "Nome")
a = ui.tab("Dados", [ui.local(base, placeholder="Nome completo"), ui.password("senha", "Senha")])
other = ui.local(a, caption="Clone")
ui.add(other, ui.input("extra","Outro"))
ui.add(a, ui.text("obs", "Notas"))
ui.remove(a, "obs")
ui.add(a, ui.local(ui.input("invisivel", "Oculto"), visible=False))
rows = [[i, ["Norte", "Sul"][i % 2]] for i in range(11)]
b = ui.tab("Lista", [ui.table("item", "Pesquisar", ["ID", "Local"], rows, page_size=3)])
v = ui.form("Agenda", [a, b], width=540)
print(v["nome"], len(v["senha"]), v["item"], len(v))
ui.reset()
''', encoding="utf-8")
    env = dict(os.environ, PATH=str(work) + os.pathsep + os.environ["PATH"])
    run = subprocess.run([exe, "run", "main.astra", "--gui"], cwd=work, env=env,
                         stdout=subprocess.PIPE, timeout=15, check=True)
    assert run.stdout.decode() == "1\nAção [literal] $name B True 0 3\nNone\nMarina 0 9 3\n", run.stdout
    assert (work / "starts").read_text() == "start\n"
    print("PASS Tk: controls, Unicode, literal input, cancel session reuse, tabs, hints, pagination and filtering")
