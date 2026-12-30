# Histórico de engenharia · Portofolio

## 30/12/2026 · Busca adaptativa e uso de contexto

[PR #33](https://github.com/brunokamino/Portofolio/pull/33) para a branch main. [Validação Graphify](https://github.com/brunokamino/Portofolio/actions/runs/52767866916) aprovada na revisão 5104e66483. Consulte [o estado atual](Current.md) e [o guia da pipeline](../.github/context/README.md).

O índice combina fontes de código e documentação. O cache usa o SHA do checkout e reaproveita documentos pelo conteúdo. O modo lexical atende revisões sem artefato compatível. Consultas pontuais aceitam a segunda fonte a partir de 85% da pontuação da primeira. Limites iniciais em [settings.json](../.github/context/settings.json), sem calibração individual.

No Work, aplicar graphify-rag e aproveitar as instruções já carregadas na sessão. Agrupar perguntas. Uma mudança de revisão exige conferir o índice e as fontes afetadas. A fila permanece em [Queue.csv](Queue.csv). Gemini fica desligado por padrão. Os testes offline cobrem limites, citações e métricas. Nenhuma chamada real ao modelo nesta implantação.
