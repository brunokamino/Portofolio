## Busca e economia de contexto

No modo Work, ao consultar ou atualizar o RAG, aplique a skill graphify-rag. Antes de carregar, confira se as instruções já estão no contexto da sessão. Reutilize-as enquanto disponíveis e vigentes. Se a skill estiver indisponível, siga este protocolo local. Não registre marcadores de sessão no repositório.

Reutilize evidências já consultadas no mesmo repositório, revisão e estado local. Para verificar o estado atual, consulte primeiro os metadados. Releia fontes alteradas ou ausentes. Diferencie o SHA do código das versões de filas externas e do estado da CI. Não reutilize índices de outra revisão. Consulte RAG/Log.md quando precisar do histórico.

Consulte RAG/Current.md e siga .github/context/README.md. Use o índice Graphify do SHA em análise e agrupe perguntas. Comece pela evidência mais específica. Expanda relações para impacto, arte ou refatoração. Confira os resultados no código. Sem índice compatível, use a busca lexical. Mantenha limites e vocabulário em .github/context/settings.json. Registre decisões, testes e pendências na retomada. Gemini é opcional e requer solicitação explícita. Separe estimativas de consumo medido pelo provedor.
