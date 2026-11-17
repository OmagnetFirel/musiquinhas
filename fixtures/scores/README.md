# Corpus de teste (local, fora do git)

Esta pasta guarda os PDFs de teste. Eles têm direitos autorais e **nunca** podem ser versionados nem entrar em builds: o `.gitignore` ignora tudo aqui, exceto este arquivo.

Nomes esperados pelos testes:

| Arquivo | Tipo |
|---|---|
| `binks-sake.pdf` | Piano, vetorial |
| `lost-woods.pdf` | Piano, vetorial |
| `gravity-falls.pdf` | Piano, vetorial |
| `swan-lake-theme.pdf` | Piano, vetorial |
| `welcome-to-duloc.pdf` | Piano + letra, vetorial |
| `the-world-we-knew.pdf` | Lead sheet, vetorial |
| `bella-ciao.pdf` | Lead sheet, vetorial |
| `como-grande-meu-amor.pdf` | Cifra, raster |
| `asa-branca.pdf` | Cifra, raster |
| `curso-de-piano-mario-mascarenhas-vol1.pdf` | Livro escaneado |

Os testes que dependem do corpus são pulados quando os arquivos não existem (por exemplo, no CI).
