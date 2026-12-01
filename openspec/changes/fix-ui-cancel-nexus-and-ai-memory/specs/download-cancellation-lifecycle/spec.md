# Specification: download-cancellation-lifecycle

## ADDED Requirements

### Requirement: Encerramento cooperativo e limpeza definitiva de operações canceladas
Quando uma operação de arquivamento é cancelada via `cancelar_operacao`, o sistema MUST sinalizar a interrupção imediata inclusive durante o download de páginas de um capítulo, executar o rollback dos arquivos e registros associados, e permitir que `limpar_operacoes_finalizadas` remova definitivamente operações concluídas ou canceladas da memória do backend.

#### Scenario: Cancelamento e limpeza do log encerram o conjunto definitivamente
- **WHEN** o usuário cancela um conjunto de downloads e aciona `Limpar Log` na aba `Downloads`
- **THEN** o backend encerra a operação em curso, remove o item da lista em memória (`self.operacoes`) e o conjunto não reaparece nem exibe mensagem de espera de conclusão após atualizações do log

#### Scenario: Exibição de grupo cancelado antes da limpeza do log
- **WHEN** um grupo cancelado ainda está visível no log antes de o usuário limpar o log e possui zero itens concluídos
- **THEN** a interface MUST exibir mensagem indicando que a operação foi cancelada e removida, e SHALL NOT exibir `"Aguardando conclusão do primeiro capítulo deste conjunto..."`
