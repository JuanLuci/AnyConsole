# Test Pattern (core de referência)

Core que não emula nada. Serve pra testar o caminho shell → core (descoberta, bind, ROM, Surface, input, save state) sem depender de nenhum emulador, e como exemplo pra quem for portar um core de verdade.

Licença MIT (ver [LICENSE](LICENSE)), igual ao `core-api`, pra que o código possa ser copiado pra dentro de cores GPL.

O que aparece na tela:
- barras de cor e uma linha que varre a tela (se a linha engasgar, tem frame perdido);
- número do frame e resolução da Surface;
- tamanho em bytes do arquivo escolhido como ROM;
- o analógico e os 16 botões, acesos quando pressionados.
