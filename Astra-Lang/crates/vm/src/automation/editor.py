"""Tk front end of astra.editor. Stdout is exclusively the JSON event stream."""
import codecs
import csv
import difflib
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sqlite3
import queue
import shlex
import xml.etree.ElementTree as ET
import stat
import subprocess
import sys
import tempfile
import threading
import time
import tkinter as tk
from tkinter import simpledialog
from tkinter import filedialog as files, messagebox as msg, ttk

LIMIT = 8 * 1024 * 1024
LANG = {".astra":"Astra", ".py":"Python", ".sql":"SQL", ".json":"JSON", ".csv":"CSV", ".xml":"XML"}
WORDS = {
    "Astra": "class def self return if else elif for in while break continue from import as try except finally print pass raise interface implements and or not True False None where select group by order",
    "SQL": "SELECT DISTINCT TOP FROM WHERE AND OR NOT LIKE CASE WHEN THEN ELSE END AS ON LEFT RIGHT INNER FULL OUTER JOIN CROSS APPLY UNION ALL ORDER BY ASC DESC GROUP HAVING WITH INSERT INTO VALUES UPDATE SET CREATE TABLE DELETE DROP ALTER DECLARE NULL IS IN OVER PARTITION LIMIT OFFSET",
    "Python": "class def self return if else elif for in while break continue from import as try except finally print pass raise lambda async await yield and or not True False None with",
    "JSON": "true false null"
}
TOKEN = re.compile(r"""(?P<comment>--[^\n]*|#[^\n]*)|(?P<string>"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')|(?P<number>\b\d+(?:\.\d+)?\b)|(?P<word>\b\w+\b)""")
DARK = ("#111827", "#1c2638", "#e1e9f5", "#91a5c1", "#5eead4", "#ab9aff", "#a1dc95", "#ffba72")
LIGHT = ("#ffffff", "#edf2f7", "#122136", "#526583", "#006d67", "#5a42be", "#186c35", "#995100")


def fingerprint(data):
    return hashlib.sha256(data).digest()


def load_text(path, encoding=None):
    with path.open("rb") as fh:
        data = fh.read(LIMIT+1)
    if len(data) > LIMIT:
        raise ValueError("O limite de abertura é 8 MiB.")
    if encoding is None:
        encoding = "utf-8-sig" if data.startswith(codecs.BOM_UTF8) else "utf-8"
        if data.startswith((codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE)):
            encoding = "utf-16" if data.startswith(codecs.BOM_UTF16_LE) else "utf-16-be-bom"
    text = data[2:].decode("utf-16-be") if encoding == "utf-16-be-bom" else data.decode(encoding)
    if "\x00" in text:
        raise ValueError("Arquivo binário ou codificação desconhecida.")
    breaks = set(re.findall(r"\r\n|\r|\n", text))
    if len(breaks) > 1:
        raise ValueError("Quebras de linha mistas. Normalize uma cópia antes de editar.")
    return text.replace("\r\n", "\n").replace("\r", "\n"), encoding, next(iter(breaks), "\n"), fingerprint(data)


def persist(path, text, encoding, newline, original):
    text = text.replace("\n", newline)
    data = codecs.BOM_UTF16_BE + text.encode("utf-16-be") if encoding == "utf-16-be-bom" else text.encode(encoding)
    if len(data) > LIMIT:
        raise ValueError("O texto excede 8 MiB.")
    if path.is_symlink():
        raise ValueError("Salve no arquivo de destino, fora do link simbólico.")
    temp = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as fh:
            temp = Path(fh.name)
            fh.write(data)
            fh.flush()
            os.fsync(fh.fileno())
        if original is not None:
            if path.stat().st_size > LIMIT:
                raise ValueError("O arquivo no disco excede 8 MiB.")
            with path.open("rb") as fh:
                if fingerprint(fh.read(LIMIT+1)) != original:
                    raise ValueError("Arquivo modificado externamente. Use Salvar como.")
            os.chmod(temp, stat.S_IMODE(path.stat().st_mode))
            os.replace(temp, path)
        else:
            os.link(temp, path)
        return fingerprint(data)
    finally:
        if temp is not None:
            temp.unlink(missing_ok=True)


def pattern(term, regex, case):
    if not term:
        raise ValueError("Informe o texto de busca.")
    return re.compile(term if regex else re.escape(term), re.M | (0 if case else re.I))


def compare(before, after):
    return "".join(difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                        fromfile="anterior", tofile="atual"))


def table_csv(text):
    try:
        dialect = csv.Sniffer().sniff(text[:4096], delimiters=";,\t|")
    except csv.Error:
        dialect = csv.excel
    rows = list(csv.reader(io.StringIO(text), dialect))
    if not rows or not rows[0] or len(rows[0]) > 128 or any(len(r) != len(rows[0]) for r in rows):
        raise ValueError("CSV vazio ou colunas inconsistentes.")
    return rows


def read_query(path, sql):
    end = time.monotonic() + 4
    conn = sqlite3.connect(path.resolve().as_uri()+"?mode=ro", uri=True, timeout=2)
    try:
        conn.execute("PRAGMA query_only=ON")
        conn.setlimit(sqlite3.SQLITE_LIMIT_LENGTH, 1048576)
        conn.setlimit(sqlite3.SQLITE_LIMIT_ATTACHED, 0)
        conn.set_progress_handler(lambda: int(time.monotonic() > end), 1000)
        if not re.match(r"^\s*(SELECT|WITH)\b", sql, re.I):
            raise ValueError("Use SELECT ou WITH em SQLite.")
        cur = conn.execute(sql)
        rows = [[x[0] for x in cur.description]]
        size = 0
        for row in cur:
            size += sum(len(str(v)) for v in row)
            if len(rows) > 1000 or size > 1048576:
                raise ValueError("Resultado grande. Reduza a consulta com LIMIT.")
            rows.append(row)
        return rows
    finally:
        conn.close()


def export_rows(path, rows):
    if path.suffix.lower() == ".xlsx":
        from openpyxl import Workbook
        wb = Workbook()
        sheet = wb.active
        for i, row in enumerate(rows, 1):
            for j, v in enumerate(row, 1):
                cell = sheet.cell(i, j, v)
                if isinstance(v, str):
                    cell.data_type = "s"
        with path.open("xb") as fh:
            wb.save(fh)
    else:
        with path.open("x", encoding="utf-8-sig", newline="") as fh:
            csv.writer(fh, delimiter=";").writerows(rows)


class Doc:
    def __init__(self, app, name, text, path, encoding, newline, digest):
        self.app, self.name, self.path = app, name, path
        self.enc, self.nl, self.digest = encoding, newline, digest
        self.dirty = False
        self.job = None
        self.frame = f = ttk.Frame(app.book)
        app.book.add(f, text=name)
        self.gutter = tk.Canvas(f, width=58, highlightthickness=0)
        self.gutter.pack(side="left", fill="y")
        y = ttk.Scrollbar(f)
        y.pack(side="right", fill="y")
        x = ttk.Scrollbar(f, orient="horizontal")
        x.pack(side="bottom", fill="x")
        self.t = t = tk.Text(f, font=("Consolas", 12), undo=True, maxundo=500, wrap="none", exportselection=False,
                              padx=12, pady=12, spacing1=2, spacing3=2, borderwidth=0,
                              highlightthickness=0, tabs=("4c",), xscrollcommand=x.set)
        t.pack(fill="both", expand=True)
        t.configure(yscrollcommand=lambda a,b: (y.set(a,b), self.schedule()))
        y.configure(command=t.yview)
        x.configure(command=t.xview)
        t.insert("1.0", text)
        t.edit_reset()
        t.edit_modified(False)
        t.bind("<<Modified>>", self.changed)
        for key in ("<Configure>", "<KeyRelease>", "<ButtonRelease-1>"):
            t.bind(key, self.schedule)
        t.bind("<Control-space>", app.complete)
        t.bind("<Control-f>", lambda event: app.search())
        t.bind("<Control-h>", lambda event: app.search())
        t.bind("<Control-a>", self.select_all)
        t.bind("<Tab>", self.indent)
        self.theme()
        app.book.select(f)
        t.focus_set()

    def select_all(self, event):
        self.t.tag_add("sel", "1.0", "end-1c")
        return "break"

    def indent(self, event):
        self.change("    ", False)
        return "break"

    def theme(self):
        bg, panel, fg, muted, accent, kw, string, num = self.app.colors
        self.t.configure(bg=bg, fg=fg, insertbackground=accent, selectbackground="#365d92", selectforeground="white")
        self.gutter.configure(bg=panel)
        for tag, color in [("comment",muted),("word",kw),("string",string),("number",num)]:
            self.t.tag_configure(tag, foreground=color)
        self.schedule()

    def changed(self, event=None):
        if self.t.edit_modified():
            self.dirty = True
            self.t.edit_modified(False)
            self.caption()
            self.schedule()

    def caption(self):
        self.app.book.tab(self.frame, text=("●  " if self.dirty else "") + self.name + "   ×")

    def schedule(self, event=None):
        if self.job is None:
            self.job = self.t.after(35, self.draw)

    def draw(self):
        self.job = None
        t = self.t
        self.gutter.delete("all")
        first = t.index("@0,0 linestart")
        pos = first
        while True:
            loc = t.dlineinfo(pos)
            if not loc:
                break
            self.gutter.create_text(47,loc[1]+2,anchor="ne",text=pos.split(".")[0],
                                    fill=self.app.colors[3],font=("Consolas",10))
            nxt = t.index(pos+" +1line")
            if t.compare(nxt, "<=", pos):
                break
            pos = nxt
        stop = t.index(f"@0,{t.winfo_height()} lineend")
        for tag in ("word","string","number","comment"):
            t.tag_remove(tag, first, stop)
        words = set(WORDS.get(self.lang(), "").lower().split())
        if words or self.lang() == "JSON":
            for m in TOKEN.finditer(t.get(first, stop)[:50000]):
                if m.lastgroup == "word" and m[0].lower() not in words:
                    continue
                t.tag_add(m.lastgroup, f"{first}+{m.start()}c", f"{first}+{m.end()}c")
        if self is self.app.doc():
            line, col = t.index("insert").split(".")
            nl = {"\n":"LF","\r\n":"CRLF","\r":"CR"}[self.nl]
            self.app.status.set(f"  {self.path or self.name}     •     {self.lang()}     •     {self.enc.upper()}   {nl}     •     Ln {line}   Col {int(col)+1}")

    def lang(self):
        return LANG.get(Path(self.name).suffix.lower(), "Texto")

    def text(self):
        return self.t.get("1.0","end-1c")

    def bounds(self, whole=True):
        if self.t.tag_ranges("sel"):
            return "sel.first", "sel.last"
        return ("1.0","end-1c") if whole else ("insert","insert")

    def chunk(self):
        return self.t.get(*self.bounds())

    def change(self, text, whole=True):
        t = self.t
        a, b = self.bounds(whole)
        a = t.index(a)
        t.edit_separator()
        t.replace(a, b, text)
        t.edit_separator()
        t.tag_remove("sel","1.0","end")
        if whole:
            t.tag_add("sel",a,f"{a}+{len(text)}c")
        t.mark_set("insert",f"{a}+{len(text)}c")
        self.changed()


class App:
    def __init__(self, root, config, binary, db):
        self.root, self.binary = root, binary
        self.docs, self.serial = {}, 0
        self.colors = DARK
        self.recent = []
        self.schema = set()
        self.macro, self.recording = [], False
        self.running = False
        self.debugger = None
        self.root.title(config["title"])
        self.root.geometry("1120x730")
        self.root.minsize(740,450)
        self.root.protocol("WM_DELETE_WINDOW", self.quit)
        self.root.report_callback_exception = lambda typ, exc, tb: msg.showerror("AstraPad++",str(exc))
        self.style = ttk.Style(root)
        self.style.theme_use("clam")
        self.status = tk.StringVar()
        self.menu = tk.Menu(root)
        root.config(menu=self.menu)
        self.section("Arquivo", [
            ("Novo","Ctrl+N",self.new),("Abrir…","Ctrl+O", self.open),
            ("Abrir pasta…","",self.folder),("Salvar","Ctrl+S",self.save),
            ("Salvar como…","Ctrl+Shift+S",lambda:self.save(True)),
            ("Salvar em UTF-8…","",lambda:self.save(True, True)),
            ("Fechar aba","Ctrl+W",self.close),("Sair","",self.quit)])
        self.section("Editar", [(name, "", lambda k=k:self.doc().t.event_generate("<<"+k+">>"))
            for name,k in [("Desfazer","Undo"),("Refazer","Redo"),("Copiar","Copy"),
                           ("Recortar","Cut"),("Colar","Paste")]] + [
            ("Localizar e substituir","Ctrl+F",self.search),("Completar palavra","Ctrl+Space",self.complete),
            ("Comparar com aba anterior","",self.diff),("Alternar tema","",self.switch)])
        self.section("Comandos Astra", [(name,"",lambda n=name:self.action(n)) for name in config["commands"]]+[
            ("Iniciar / parar gravação","",self.record),("Repetir comandos","",self.replay)])
        data = [("Visualizar CSV","",lambda:self.grid(table_csv(self.doc().chunk()))),
                ("Formatar JSON","",lambda:self.doc().change(json.dumps(json.loads(self.doc().chunk()),indent=2,ensure_ascii=False))),
                ("CSV para JSON","",self.convert),("JSON para CSV","",self.csv_output),
                ("CSV para XML","",self.xml_output),("Formatar SQL…","",self.format_sql)]
        if db:
            data += [("Consultar SQLite…","",self.sql),("Histórico desta sessão","",self.history)]
        self.section("Dados",data)
        self.section("Executar",[("Depurar Astra","F7",self.debug),
                                  ("Comando local…","",lambda:self.run("command")),
                                  ("Estado do Git","",lambda:self.run("git")),
                                  ("Astra","F5",lambda:self.run("run")),
                                  ("Verificar Astra","F6",lambda:self.run("check")),
                                  ("Perfil Astra","",lambda:self.run("profile")),
                                  ("Python","",lambda:self.run("python"))])
        for key, fn in [("n",self.new),("o",self.open),("s",self.save),("w",self.close),("f",self.search)]:
            root.bind("<Control-"+key+">", lambda e, fn=fn: fn())
        root.bind("<Control-Shift-S>",lambda e:self.save(True))
        root.bind("<F7>",lambda e:self.debug())
        root.bind("<F5>",lambda e:self.run("run"))
        root.bind("<F6>",lambda e:self.run("check"))
        bar = ttk.Frame(root, padding=(8,7))
        bar.pack(fill="x")
        ttk.Label(bar,text="  AstraPad++   ",style="Logo.TLabel").pack(side="left")
        for name, fn in [("Novo",self.new),("Abrir",self.open),("Salvar",self.save),
                         ("Buscar",self.search),("Executar  F5",lambda:self.run("run")),("Tema",self.switch)]:
            ttk.Button(bar,text=name,command=fn).pack(side="left",padx=2)
        self.record_state = ttk.Label(bar,text="")
        self.record_state.pack(side="right",padx=8)
        ttk.Label(root, textvariable=self.status, padding=6).pack(side="bottom",fill="x")
        self.findbar = ttk.Frame(root, padding=6)
        self.term, self.repl = tk.StringVar(), tk.StringVar()
        self.regex, self.case = tk.BooleanVar(), tk.BooleanVar()
        self.entry = ttk.Entry(self.findbar,textvariable=self.term,width=18)
        self.entry.pack(side="left")
        self.entry.bind("<Return>",lambda e:self.find())
        ttk.Entry(self.findbar,textvariable=self.repl,width=18).pack(side="left",padx=5)
        for label, var in [("Regex",self.regex),("Aa",self.case)]:
            ttk.Checkbutton(self.findbar,text=label,variable=var).pack(side="left")
        for label, fn in [("Próxima",self.find),("Substituir",self.replace),
                          ("Todas",lambda:self.replace(True)),("×",self.findbar.pack_forget)]:
            ttk.Button(self.findbar,text=label,command=fn,width=len(label)+2).pack(side="left",padx=2)
        root.bind("<Escape>",lambda e:self.findbar.pack_forget())
        self.pane = ttk.Panedwindow(root,orient="horizontal")
        self.pane.pack(fill="both",expand=True)
        self.files = ttk.Treeview(self.pane,show="tree")
        self.files.bind("<Double-1>",self.choose)
        self.book = ttk.Notebook(self.pane)
        self.pane.add(self.book,weight=1)
        self.book.bind("<<NotebookTabChanged>>",self.selected)
        self.book.bind("<Button-2>",self.tab_close)
        self.book.bind("<ButtonRelease-1>",self.click)
        self.theme()
        self.new()
        if hasattr(root,"drop_target_register"):
            root.drop_target_register("DND_Files")
            root.dnd_bind("<<Drop>>",self.drop)

    def drop(self,event):
        for item in self.root.tk.splitlist(event.data):
            p = Path(item)
            if p.is_file():
                self.open(p)
            elif p.is_dir():
                self.browse(p)

    def section(self, name, entries):
        menu = tk.Menu(self.menu,tearoff=0)
        self.menu.add_cascade(label=name,menu=menu)
        for label, shortcut, command in entries:
            menu.add_command(label=label,accelerator=shortcut,command=command)

    def theme(self):
        bg,panel,fg,muted,accent,*_ = self.colors
        self.style.configure(".",background=panel,foreground=fg,fieldbackground=bg,borderwidth=0)
        self.style.configure("TNotebook.Tab",padding=(14,8),background=panel,foreground=muted)
        self.style.map("TNotebook.Tab",background=[("selected",bg)],foreground=[("selected",accent)])
        self.style.configure("Logo.TLabel",foreground=accent,font=("Segoe UI",12,"bold"))
        self.style.configure("Treeview",background=bg,fieldbackground=bg,foreground=fg,rowheight=25)
        self.style.map("TButton",background=[("active","#35669b")],foreground=[("active","white")])
        for d in self.docs.values():
            d.theme()

    def switch(self):
        self.colors = LIGHT if self.colors == DARK else DARK
        self.theme()

    def doc(self):
        return self.docs.get(self.book.select())

    def selected(self, event=None):
        if self.doc():
            self.doc().t.focus_set()
            self.doc().schedule()

    def new(self, text="", name=None, path=None, enc="utf-8", nl="\n", digest=None):
        self.serial += 1
        d = Doc(self,name or f"Sem título {self.serial}",text,path,enc,nl,digest)
        self.docs[str(d.frame)] = d
        if text and path is None:
            d.dirty = True
        d.caption()
        return d

    def tab_close(self,e):
        self.book.select(self.book.index(f"@{e.x},{e.y}"))
        self.close()

    def click(self,e):
        try:
            i = self.book.index(f"@{e.x},{e.y}")
            if self.book.identify(e.x,e.y) == "label":
                try:
                    if self.book.index(f"@{e.x+19},{e.y}") == i:
                        return
                except tk.TclError:
                    pass
                self.tab_close(e)
        except tk.TclError:
            pass

    def folder(self):
        folder = files.askdirectory()
        if folder:
            self.browse(Path(folder))

    def browse(self,path):
        self.files.delete(*self.files.get_children())
        self.files.insert("", "end", text="↑  Pasta anterior", values=[str(path.parent)])
        for p in sorted(path.iterdir(),key=lambda v:(not v.is_dir(),v.name.lower()))[:2000]:
            self.files.insert("", "end",text=("▸ " if p.is_dir() else "  ")+p.name,values=[str(p)])
        if str(self.files) not in self.pane.panes():
            self.pane.insert(0,self.files,weight=0)

    def choose(self,e):
        i = self.files.identify_row(e.y)
        if i:
            path = Path(self.files.item(i,"values")[0])
            if path.is_dir():
                self.browse(path)
            elif path.is_file():
                self.open(path)

    def open(self,path=None):
        if not path:
            path = files.askopenfilename()
        if not path:
            return
        p = Path(path).resolve()
        for d in self.docs.values():
            if d.path == p:
                self.book.select(d.frame)
                return d
        try:
            text,enc,nl,digest = load_text(p)
        except UnicodeDecodeError:
            if not msg.askyesno("Codificação","Tentar abrir como Windows-1252?"):
                return
            text,enc,nl,digest = load_text(p,"cp1252")
        return self.new(text,p.name,p,enc,nl,digest)

    def save(self, save_as=False, utf8=False):
        d = self.doc()
        p = d.path
        if save_as or not p:
            value = files.asksaveasfilename(initialfile=d.name)
            if not value:
                return False
            p = Path(value).absolute()
            if any(o.path == p for o in self.docs.values() if o != d):
                raise ValueError("Feche a outra aba que usa este caminho.")
        original = d.digest
        if p != d.path:
            original = None
            if p.exists():
                if not msg.askyesno("Substituir",f"Substituir {p.name}?"):
                    return False
                with p.open("rb") as fh:
                    original = fingerprint(fh.read(LIMIT+1))
        enc = "utf-8" if utf8 else d.enc
        digest = persist(p,d.text(),enc,d.nl,original)
        d.enc,d.digest,d.path,d.name = enc,digest,p,p.name
        d.t.edit_modified(False)
        d.dirty = False
        d.caption()
        d.schedule()
        return True

    def confirm(self,d):
        if not d.dirty and not d.t.edit_modified():
            return True
        self.book.select(d.frame)
        answer = msg.askyesnocancel("AstraPad++",f"Salvar {d.name} antes de fechar?")
        return answer is not None and (not answer or self.save())

    def close(self):
        d = self.doc()
        if d and self.confirm(d):
            self.docs.pop(str(d.frame))
            if d.job:
                d.t.after_cancel(d.job)
            d.frame.destroy()
            if not self.docs:
                self.new()

    def quit(self):
        if all(self.confirm(d) for d in list(self.docs.values())):
            if self.debugger is not None and self.debugger.poll() is None:
                self.debugger.kill()
            self.root.destroy()

    def search(self):
        self.findbar.pack(before=self.pane,fill="x")
        self.entry.focus_set()
        self.entry.selection_range(0,"end")
        return "break"

    def find(self):
        d = self.doc()
        t = d.t
        start = len(t.get("1.0","insert"))
        text = d.text()
        rx = pattern(self.term.get(),self.regex.get(),self.case.get())
        match = rx.search(text,start) or rx.search(text)
        if not match or not match[0]:
            self.status.set("Nenhuma ocorrência não vazia.")
            return
        a,b = f"1.0+{match.start()}c", f"1.0+{match.end()}c"
        t.tag_remove("sel","1.0","end")
        t.tag_add("sel",a,b)
        t.mark_set("insert",b)
        t.see(a)

    def replace(self, every=False):
        d = self.doc()
        rx = pattern(self.term.get(),self.regex.get(),self.case.get())
        text = self.repl.get()
        repl = text if self.regex.get() else lambda m:text
        if every:
            out,n = rx.subn(repl,d.text())
            if n:
                d.t.tag_remove("sel","1.0","end")
                d.change(out)
                d.t.tag_remove("sel","1.0","end")
            self.status.set(f"{n} substituições")
        else:
            if d.t.tag_ranges("sel") and rx.fullmatch(d.chunk()):
                d.change(rx.sub(repl,d.chunk(),count=1))
            self.find()

    def complete(self,event=None):
        d = self.doc()
        t = d.t
        head = t.get("insert linestart","insert")
        m = re.search(r"\w+$",head)
        prefix = m[0] if m else ""
        words = set(WORDS.get(d.lang(),"").split()) | (self.schema if d.lang()=="SQL" else set()) | set(re.findall(r"\w{3,}",d.text()[:150000]))
        menu = tk.Menu(t,tearoff=False)
        for word in sorted(w for w in words if w.lower().startswith(prefix.lower()) and w!=prefix)[:30]:
            menu.add_command(label=word,command=lambda w=word:t.insert("insert",w[len(prefix):]))
        box = t.bbox("insert")
        if box and menu.index("end") is not None:
            menu.tk_popup(t.winfo_rootx()+box[0],t.winfo_rooty()+box[1]+box[3])
        return "break"

    def record(self):
        self.recording = not self.recording
        if self.recording:
            self.macro = []
        self.record_state.configure(text="● Gravando comandos" if self.recording else f"{len(self.macro)} comandos")

    def replay(self):
        if not self.recording:
            for name in self.macro:
                if not self.action(name):
                    break

    def action(self,name):
        d = self.doc()
        raw = json.dumps({"label":name,"text":d.chunk()},ensure_ascii=False)
        if len(raw.encode()) > 220000:
            raise ValueError("Selecione um trecho menor para este comando.")
        print(raw,flush=True)
        response = json.loads(sys.stdin.readline())
        if "error" in response:
            msg.showerror("Comando",response["error"])
            return False
        d.change(response["text"])
        if self.recording:
            self.macro.append(name)
        return True

    def convert(self):
        rows = table_csv(self.doc().chunk())
        if len(set(rows[0])) != len(rows[0]):
            raise ValueError("Há cabeçalhos repetidos.")
        data = [dict(zip(rows[0],r)) for r in rows[1:]]
        self.new(json.dumps(data,ensure_ascii=False,indent=2),"Convertido.json")

    def csv_output(self):
        rows = json.loads(self.doc().chunk())
        if not isinstance(rows,list) or not rows or not all(isinstance(r,dict) for r in rows):
            raise ValueError("Use uma lista de objetos JSON.")
        out = io.StringIO(newline="")
        writer = csv.DictWriter(out, fieldnames=list(rows[0]), delimiter=";",lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
        self.new(out.getvalue(),"Convertido.csv")

    def xml_output(self):
        rows = table_csv(self.doc().chunk())
        tree = ET.Element("rows")
        for row in rows[1:]:
            target = ET.SubElement(tree,"row")
            for name, value in zip(rows[0],row):
                ET.SubElement(target,"field", name=name).text = value
        ET.indent(tree)
        self.new(ET.tostring(tree,encoding="unicode"),"Convertido.xml")

    def format_sql(self):
        try:
            import sqlparse
        except ImportError:
            raise ValueError("Instale sqlparse no Python usado pelo AstraPad++.")
        self.new(sqlparse.format(self.doc().chunk(),reindent=True,keyword_case="upper"), "Formatado.sql")

    def diff(self):
        i = self.book.index("current")
        if i < 1:
            raise ValueError("Selecione uma aba à direita da original.")
        previous = self.docs[self.book.tabs()[i-1]]
        self.new(compare(previous.text(), self.doc().text()) or "Sem diferenças","Comparação.diff")

    def sql(self):
        path = files.askopenfilename(title="Banco SQLite para leitura")
        if path:
            sql = self.doc().chunk()
            rows = read_query(Path(path),sql)
            self.schema = set(rows[0])
            self.schema.update(r[0] for r in read_query(Path(path),"SELECT name FROM sqlite_master WHERE type IN ('table','view') LIMIT 500")[1:])
            self.recent = (self.recent+[sql])[-20:]
            self.grid(rows)

    def history(self):
        self.new("\n\n".join(self.recent),"Histórico.sql")

    def grid(self,rows):
        if len(rows) > 10001:
            raise ValueError("A prévia aceita até 10.000 linhas de dados.")
        win = tk.Toplevel(self.root)
        win.title("Dados • " + str(len(rows)-1) + " linhas")
        win.geometry("820x470")
        def save_grid():
            dest = files.asksaveasfilename(parent=win,defaultextension=".csv",filetypes=[("CSV","*.csv"),("Excel","*.xlsx")])
            if dest:
                export_rows(Path(dest),rows)
        ttk.Button(win,text="Exportar como…",command=save_grid).pack(anchor="e",padx=8,pady=5)
        tree = ttk.Treeview(win,columns=list(range(len(rows[0]))),show="headings")
        for i,h in enumerate(rows[0]):
            tree.heading(i,text=str(h))
            tree.column(i,width=155,stretch=False)
        for orient,side,fill in [("horizontal","bottom","x"),("vertical","right","y")]:
            axis = "x" if side=="bottom" else "y"
            scroll = ttk.Scrollbar(win,orient=orient,command=getattr(tree,axis+"view"))
            scroll.pack(side=side,fill=fill)
            tree.configure(**{axis+"scrollcommand":scroll.set})
        tree.pack(fill="both",expand=True)
        for row in rows[1:]:
            tree.insert("","end",values=["NULL" if v is None else str(v) for v in row])

    def debug(self):
        if self.debugger and self.debugger.poll() is None:
            raise ValueError("Já existe uma sessão de depuração.")
        d = self.doc()
        if (d.dirty or not d.path or d.t.edit_modified()) and not self.save():
            return
        if d.path.suffix.lower() != ".astra":
            raise ValueError("Selecione um arquivo .astra")
        if not msg.askyesno("Depurar",f"Executar {d.path} no depurador Astra?"):
            return
        proc = self.debugger = subprocess.Popen([self.binary,"debug",str(d.path)],cwd=d.path.parent,
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,bufsize=0)
        win = tk.Toplevel(self.root)
        win.title("Astra • Depuração")
        log = tk.Text(win,height=20,width=90,wrap="word",bg=self.colors[0],fg=self.colors[2])
        log.pack(fill="both",expand=True)
        events = queue.Queue()
        def reader():
            total = 0
            while chunk := proc.stdout.read(4096):
                total += len(chunk)
                if total > 500000:
                    events.put("Limite de saída atingido.")
                    proc.kill()
                    break
                events.put(chunk.decode("utf8","replace"))
            events.put(f"\nFim • {proc.wait()}")
        def poll():
            while not events.empty():
                log.insert("end",events.get())
                log.see("end")
            if thread.is_alive() or not events.empty():
                win.after(100,poll)
        def send(cmd):
            if proc.poll() is None:
                proc.stdin.write((cmd+"\n").encode())
        def stop():
            if proc.poll() is None:
                proc.kill()
            win.destroy()
        thread = threading.Thread(target=reader,daemon=True)
        thread.start()
        win.protocol("WM_DELETE_WINDOW",stop)
        for label,cmd in [("Passo","s"),("Continuar","c"),("Parar","q")]:
            ttk.Button(win,text=label,command=lambda k=cmd:send(k)).pack(side="left")
        line = ttk.Spinbox(win,from_=1,to=10000000,width=8)
        line.set("1")
        line.pack(side="left")
        ttk.Button(win,text="Até linha",command=lambda:send("b "+str(int(line.get())))).pack(side="left")
        ttk.Button(win,text="Encerrar",command=stop).pack(side="right")
        poll()

    def run(self,mode):
        if self.running:
            raise ValueError("Há uma execução em curso.")
        doc = self.doc()
        if doc.dirty or not doc.path or doc.t.edit_modified():
            if not self.save():
                return
        p = doc.path
        if mode not in ("git","command") and p.suffix.lower() != (".py" if mode=="python" else ".astra"):
            raise ValueError("Confira a extensão da aba e o interpretador escolhido.")
        request = ""
        if mode == "command":
            request = simpledialog.askstring("Comando local",f"Diretório: {p.parent}\nComando e argumentos, sem shell:")
            if not request or not request.strip():
                return
        if not msg.askyesno("Executar arquivo confiável?", f"{request or mode} • {p}\nPython pode acessar seus arquivos."):
            return
        cmd = [sys.executable,"-I",str(p)] if mode=="python" else [self.binary,mode,str(p)]
        if mode == "command":
            cmd = shlex.split(request)
        if mode == "git":
            cmd = ["git","--no-optional-locks","-c","core.fsmonitor=false","status","--short","--branch"]
        self.running = True
        self.status.set("Executando…")
        result = []
        def worker():
            try:
                with tempfile.TemporaryFile() as output:
                    with subprocess.Popen(cmd, cwd=p.parent,stdin=subprocess.DEVNULL,
                                          stdout=output,stderr=subprocess.STDOUT) as proc:
                        end = time.monotonic()+12
                        while proc.poll() is None:
                            if time.monotonic() > end or os.fstat(output.fileno()).st_size > 250000:
                                proc.kill()
                                break
                            time.sleep(.05)
                        code = proc.wait()
                    output.seek(0)
                    result.append(f"Saída {code} • {p.name}\n"+output.read(250000).decode("utf-8","replace"))
            except Exception as exc:
                result.append(str(exc))
        def poll():
            if result:
                self.running = False
                self.new(result[0],"Saída.txt")
            else:
                self.root.after(100,poll)
        threading.Thread(target=worker,daemon=True).start()
        poll()


if __name__ == "__main__":
    config = json.loads(sys.stdin.readline())
    try:
        from tkinterdnd2 import TkinterDnD
        root = TkinterDnD.Tk()
    except (ImportError, RuntimeError, tk.TclError):
        root = tk.Tk()
    app = App(root,config,sys.argv[1],sys.argv[2]=="true")
    root.mainloop()
