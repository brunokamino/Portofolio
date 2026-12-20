from pathlib import Path
import subprocess, re, html, os
from urllib.parse import urljoin
chapters={"GUIA_PT_BR":"Linguagem e funções","PROJETOS_UI":"AstraUI e projetos","NATIVAS":"Arquivos, rede e SQLite","ASTRA_09":"Coleções e consultas","OBJETOS32":"Objetos e dados","MVC_DAO":"MVC e DAO","DADOS_BANCOS":"AstraData e AstraDB","APLICACOES":"Do pedido à API","ASTRANUM":"Matrizes e vetores","METODOS_E_JANELAS":"Métodos e diálogos","INDICE_API":"Índice de funções"}
base="https://github.com/brunokamino/Portofolio/blob/"+os.getenv("GITHUB_SHA", "main")+"/Astra-Lang/docs/"
out=[]
links=[]
for i,(k,title) in enumerate(chapters.items(),1):
    md=(Path('../Astra-Lang/docs') / (k+'.md')).read_text(encoding='utf-8')
    md=re.sub(r'!\[([^\]]*)\]\(',r'[Ver figura · \1](',md)
    page=subprocess.check_output(['pandoc','-f','gfm','-t','html5','--wrap=none','--no-highlight'],input=md,text=True)
    def fix(m):
        link=m[1]
        if link.startswith('#'): return m[0]
        name=link.split('#')[0].removesuffix('.md')
        url='#'+name if name in chapters else urljoin(base,link)
        return 'href="'+html.escape(url)+'"'
    page=re.sub(r'href="([^"]+)"',fix,page)
    if k=='INDICE_API': page=page.replace('<h2 id="','<h2 id="api-')
    page=re.sub(r'<table.*?>', '<div class="table"><table>',page).replace('</table>','</table></div>')
    page=re.sub(r'<colgroup>.*?</colgroup>','',page,flags=re.S)
    links.append(f'<a href="#{k}"><b>{i:02}</b> {title}</a>')
    out.append(f'<article id="{k}"><small>CAPÍTULO {i:02}</small>{page}</article>')
template=Path('template.html').read_text(encoding='utf-8')
Path('Astra-Manual-PT-BR.html').write_text(template.replace('CHAPTERS',''.join(links)).replace('CONTENT',''.join(out)), encoding='utf-8')
