# Proposal

## Why

O R36S travou e reiniciou sozinho em 2026-12-20, 5 segundos depois de um jogo de PSP fechar (boot 38). O travamento é do sistema inteiro, pode acontecer em qualquer volta de um jogo com overclock para o menu, e faz perder o que não foi salvo. A causa foi reproduzida e provada no mesmo dia.

## What Changes

- **Correção no kernel do R36S:** o driver da GPU deixa de trocar o relógio com a GPU desligada pela economia de energia; a velocidade pedida é aplicada quando ela acorda.
- **Roteiro de teste do travamento**, guardado no repositório, para provar a correção e conferir versões futuras do kernel.
- Os 520 MHz do overclock da GPU ficam: o travamento também acontece entre 200 e 480 MHz.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `gpu-driver`: requisito novo, a GPU troca de limite de velocidade e acorda sem travar o console.

## Impact

- `kernel/patches/0038-*` (só o `panfrost`, usado pelo R36S; o GA36 usa o `lima` e não muda).
- `tests/device/`: o roteiro do travamento.
- Build do kernel do R36S e instalação; nenhum dado do usuário muda.
