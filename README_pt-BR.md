# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · **Português (Brasil)** · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Mantenha o registro DNS da Cloudflare apontando para seu IP público, mesmo quando o provedor mudar o endereço.** O ElgDDNS é um cliente leve de DNS dinâmico (DDNS) escrito em Rust. Você pode usá-lo em um computador, NAS ou roteador da sua rede. Ao ativar as atualizações em segundo plano, ele verifica o IP a cada minuto por padrão, mesmo depois que você fecha o terminal. Só altera o DNS quando necessário.

[Baixar uma versão](https://github.com/ELGLabs/ElgDDNS/releases) · [Escolher entre as versões dinâmica, estática e Lite (em inglês)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Configurar ou sincronizar pela linha de comando
./elgddns tui   # Abrir o painel interativo do Ratatui
```

![Tela de entrada do nome do host no ElgDDNS em um terminal de 112×32, com uma linha animada entre os dois logotipos](docs/tui.gif)

## Compilar a partir do código-fonte

Use a versão estável do Rust e um compilador C. O projeto foi testado com Rust 1.95 no Linux. No Debian ou Ubuntu, instale `build-essential`, `pkg-config` e `cmake`. Se usar a libcurl do sistema, instale também `libcurl4-openssl-dev` e `ca-certificates`. No macOS, instale o Xcode Command Line Tools.

Execute os comandos a seguir na raiz do repositório. Se quiser agendar atualizações, mova o executável para o local definitivo antes de executá-lo pela primeira vez.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

No Windows, após compilar, execute `.\target\release\elgddns.exe tui` na raiz do repositório. Para gerar uma versão menor, apenas com a CLI e suporte a atualizações em segundo plano, use `cargo build --locked --release --no-default-features`.

[Plataformas, OpenWrt e Docker (em inglês)](docs/en/platforms.md)

## Conectar à Cloudflare

1. Escolha um nome de host exclusivo para o DDNS, como `home.example.com`, em uma zona ativa na Cloudflare. Digite nomes de domínio internacionalizados em formato Punycode.
2. Crie um [token de API da Cloudflare](https://dash.cloudflare.com/profile/api-tokens) exclusivo para o dispositivo. Conceda as permissões **Zone Read** e **DNS Write** (**DNS Edit** em alguns painéis). Restrinja o acesso às zonas que precisam de atualização. Não use a Global API Key.
3. Execute um dos comandos acima. Digite um nome ou vários nomes separados por vírgulas, como `example.com, home.example.com, nas.example.net`. Cole o token no campo oculto. O ElgDDNS identifica os IDs da zona e dos registros de cada nome.
4. Confira os endereços IP detectados e as alterações de DNS propostas. Pressione `Y` somente se o dispositivo, o nome do host e os tipos de registro estiverem corretos. Se o sistema não tiver um repositório de chaves disponível, escolha uma senha exclusiva de pelo menos 12 caracteres para criptografar o token.
5. Para continuar sincronizando após fechar o terminal, pressione `Y` ao ver **Enable background updates?** Pressione `Enter` para usar o intervalo padrão de 1 minuto ou digite um número inteiro de **1 a 1440** minutos, como `7` ou `90`. Aguarde a mensagem **You can close the terminal** antes de sair.

**Até 16 domínios e subdomínios** podem usar o IP público deste dispositivo e o mesmo agendamento. Cada nome aceita no máximo um registro A e um AAAA. Confira cada nome. Só a última confirmação aplica as alterações no DNS. Se usar tokens diferentes, adicione cada grupo separadamente.

Pressione `E` no painel para abrir **Settings → Hostnames & tokens** ou use o menu da CLI depois de sincronizar. Use `A` para adicionar, `E` para editar o nome ou token e `R` para deixar de gerenciar um nome neste dispositivo. Os registros permanecem na Cloudflare. Pressione `Enter` no campo do token para reutilizar o do nome exibido.

**Atualizando da `v0.0.1`?** Antes de adicionar um segundo nome, atualize o executável da tarefa agendada e reinicie o processo ou serviço antigo. A nova versão abre automaticamente o cofre de um único nome. Versões anteriores não leem cofres com vários nomes.

## Alterar ou interromper as atualizações em segundo plano

Abra `./elgddns tui`, pressione `S` (Settings) → `Enter` (Timer) e depois `Y`. Digite o novo intervalo, pressione `Enter` para manter o valor exibido ou digite `0` e confirme para parar. Na CLI, escolha `T` depois de sincronizar. Escolha `N` para manter as configurações atuais. Em um script não interativo, a CLI sincroniza uma única vez por padrão.

**Confira a linha `Timer` antes de encerrar a sessão ou reiniciar o sistema.** Tarefas vinculadas à conta podem exigir que você entre novamente. Se aparecer `Background / … min`, inicie o processo em segundo plano novamente após a reinicialização. Para servidores que precisam funcionar continuamente, veja [como iniciar com o sistema](docs/en/services.md) e [como funciona o agendamento em cada sistema operacional](docs/en/operations.md#background-updates) em inglês.

## Controles do painel

Pressione `S` para abrir **Settings**. Navegue com `↑` / `↓` ou `Tab` e pressione `Enter` para abrir ou alternar uma opção. Você também pode clicar na linha. Volte com `Esc`. Os ajustes de tela e mouse valem apenas para a sessão atual. Na visão geral, **Q Close UI** fecha o painel sem alterar o agendamento.

Clique nos botões se o terminal aceitar o uso do mouse. Arrastar o ponteiro sobre um botão cancela o clique. Para copiar texto, pressione `F2`, selecione o texto normalmente e pressione `F2` outra vez para devolver o controle do mouse ao painel. Alguns terminais também permitem selecionar texto mantendo `Shift` pressionado.

| Tecla | Ação |
| --- | --- |
| `F2` | Alternar entre controle do mouse e seleção de texto |
| `F3` | Pausar ou retomar a animação |
| `F4` | Alternar entre pixels detalhados e blocos ASCII se os caracteres aparecerem incorretamente |
| `↑` / `↓` ou roda do mouse | Rolar quando o conteúdo não couber na janela |
| `U` | Verificar todos os nomes agora, mesmo com o IP em cache |
| `E` | Abrir a lista de nomes |
| `←` / `→` | Alternar entre nomes no painel |
| `S` | Abrir `Settings` para ajustar o agendamento, nome do host, token, tela e mouse |
| `T` | Ativar, reagendar ou interromper as atualizações em segundo plano |
| `F` | Alternar entre cores e modo monocromático na visão geral |
| `Q` / `Esc` | Sair do painel ou cancelar a ação atual |

**Tamanho da janela.** Um terminal colorido de 80×24 com UTF-8 exibe os dois logotipos e o título em negrito. A partir de 92 colunas, se houver altura suficiente, o nome ElgDDNS aparece em destaque. Janelas menores usam um título de uma linha para dar espaço ao formulário. O tamanho mínimo é 40×14. Se não conseguir ver todas as alterações de DNS, amplie a janela antes de confirmar.

**Exibição e animação.** O ElgDDNS detecta o tipo de terminal e o suporte a cores e a UTF-8. Ele não consegue verificar todos os caracteres da fonte. Pressione `F4` se vir quadrados ou linhas interrompidas. Defina `NO_MOTION=1` para iniciar sem animação ou `NO_COLOR=1` para usar o modo monocromático. Com `TERM=dumb`, o programa usa perguntas em texto simples.

A animação é limitada a 8 quadros por segundo, 4 via SSH e 2,5 em MIPS. Ela pausa durante a seleção de texto ou quando o terminal informa que perdeu o foco. A CLI e as verificações agendadas não exibem o painel.

## O que muda no DNS?

- **Registros existentes.** O ElgDDNS usa [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) para alterar apenas o IP, mantendo o TTL e as configurações de proxy. Na configuração inicial, só assume o gerenciamento das famílias de endereços já presentes que o dispositivo consegue detectar.
- **Novos nomes de host.** Conforme a conexão disponível, o ElgDDNS propõe criar um registro A, um AAAA ou ambos. **Os novos registros usam DNS only e expõem o IP público.** O TTL fica em Auto.
- **Conflitos.** Um CNAME, registros duplicados do mesmo tipo ou uma mudança de ID impedem a atualização afetada. Se uma família de endereços perder a conexão, a outra pode continuar sincronizando. O ElgDDNS nunca exclui registros.
- **IP sem mudanças.** Cada verificação agendada consulta o DNS da Cloudflare. Uma consulta por nome cobre A e AAAA. Se um nome falhar, os outros continuam sincronizando. Só os registros divergentes são alterados. **Last auto sync** mostra a última sincronização automática bem-sucedida e **DNS verified** indica quando cada registro foi verificado com sucesso pela última vez.
- **Detecção do IP.** No OpenWrt, o ElgDDNS dá preferência ao IPv4 público da WAN se houver apenas um. Nos demais casos, consulta o serviço de diagnóstico [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) por HTTPS. Se não conseguir obter um IP válido, mantém o DNS dessa família de endereços como está.

O DDNS não abre portas no roteador nem contorna o CGNAT. Se usar VPN ou várias conexões de internet, confira o IP detectado antes de confirmar.

## Dados locais e segurança

O ElgDDNS armazena os arquivos em `~/.elglabs/elgddns/`. O arquivo criptografado `vault.bin` contém os tokens e a configuração. O `state.json` guarda em cache os IPs, hashes dos identificadores dos registros, indicadores de falha e horários de verificação. O `schedule.json` armazena o agendamento. Arquivos de bloqueio impedem atualizações simultâneas. O token só é enviado a `api.cloudflare.com` por HTTPS. A ELGLabs não opera nenhum servidor intermediário.

Consulte o [guia de proteção do cofre, substituição do token e remoção do agendamento (em inglês)](docs/en/operations.md). Se suspeitar de vazamento, [troque o token na Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) imediatamente.

## Licença

O ElgDDNS é distribuído sob a [GNU GPL versão 3](LICENSE) (`GPL-3.0-only`). Ao distribuir uma versão modificada coberta pela GPL, mantenha a licença e forneça o código-fonte correspondente de acordo com os termos dela. As [perguntas frequentes do GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) explicam o uso privado e a redistribuição.
