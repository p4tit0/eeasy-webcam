# eeasy-webcam

[English](README.md)

Um programa substituto para uma "4K AI Webcam" genérica com motores de giro e
inclinação (USB `1d6b:0102`, placa `SV823-CC2008-V1.0`, SoC Eeasy SV823, sensor
GC4663) e aplicativos para controlá-la por USB no PC, escritos em Rust.

Foi desenvolvido e testado em uma única unidade. Outras câmeras vendidas com o
mesmo nome podem ter hardware diferente.

## O que faz

- Webcam UVC: MJPEG em 1280x720, 1920x1080 e 2560x1440, a 25 ou 15 quadros por
  segundo. O sensor tem 4 megapixels, então não há 4K de verdade.
- Ajustes de imagem, predefinições, espelhamento e rotação, salvos na câmera.
- Rastreamento de pessoas e rostos com os motores.
- Movimento pelo PC ou pelo controle remoto, com duas posições salvas, e até
  oito com nome e zoom pelo PC.
- Modo privacidade (vídeo preto), indicado pela luz.
- Cinco gestos com a mão, cada um com a ação escolhida, desligados de fábrica.
- Zoom digital de até 4 vezes.
- Uma linha de texto, a data e hora e até 3 imagens sobre o vídeo.

O microfone não é suportado.

## Download

A [versão mais recente](https://github.com/p4tit0/eeasy-webcam/releases/latest)
tem o aplicativo para Linux e Windows, que se atualiza sozinho.

## Uso

A documentação detalhada está em inglês.

| Documento | Conteúdo |
| --- | --- |
| [docs/app.md](docs/app.md) | o aplicativo com janela, Linux e Windows |
| [docs/control.md](docs/control.md) | linha de comando, controle remoto, gestos, protocolo |
| [docs/webcam.md](docs/webcam.md) | como o lado da câmera funciona e inicia |

```sh
cargo run --release -p eeasy-app     # janela
cargo run --release -p eeasy -- get  # linha de comando
```

Os programas do PC exigem Rust 1.95 ou mais novo.

## Instalação em uma câmera

**Isto altera a partição do sistema da câmera. Não há forma conhecida de
recuperar uma câmera que deixe de iniciar.** É preciso ter um console serial na
placa (UART a 115200 baud) e um backup verificado de toda a memória flash antes
de qualquer coisa.

1. Compile os programas da câmera com `scripts/build-camera.sh` (Docker).
2. Gere a imagem do sistema com o gancho de partida a partir do seu próprio
   backup, com `scripts/build-rootfs.sh`, e grave-a com `crates/installer`,
   conforme [docs/boot-hook.md](docs/boot-hook.md).
3. Copie `camera/start.sh`, `camera/gadget.sh` e o binário `webcam` para
   `/data/custom`, crie `/data/custom/boot-once` e reinicie.

A câmera mantém o programa do fabricante, que volta a assumir após três partidas
com falha. As bibliotecas do fabricante que já estão nela são usadas em tempo de
execução; nenhuma é distribuída aqui.

## Organização

| Caminho | Conteúdo |
| --- | --- |
| `crates/webcam` | o programa que roda na câmera |
| `crates/vendor` | ligação com as bibliotecas da câmera, ver [docs/vendor-abi.md](docs/vendor-abi.md) |
| `crates/uvc`, `crates/protocol` | requisições de vídeo USB e mensagens de controle |
| `crates/eeasy`, `crates/app` | linha de comando e janela no PC |
| `crates/installer`, `crates/probe` | ferramentas de gravação e de exploração do hardware |

## Licença

[MIT](LICENSE).
