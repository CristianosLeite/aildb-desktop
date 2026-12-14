# aildb-desktop

The desktop client of [aildb](https://github.com/CristianosLeite/aildb),
a local, file-based vector database in one portable file. It is a
window in which a directory is indexed and searched in words, and the
file of an index is built, checked, browsed and searched. The engine
is in the executable: it starts no other program, asks no server, and
computes the embeddings itself from a model file on the disk.

It is installed by `aildb-installer`, which puts the window and the
command `aildb` on a machine in the variant that fits its graphics
card, fetches an embedding model and can take everything away again:
[docs/install.md](docs/install.md).

It is built from a checkout of this repository; cargo fetches the
engine, aildb at the tag that `Cargo.toml` names:

```
make
target/release/aildb-desktop
```

[docs/desktop.md](docs/desktop.md) has the window and what a build
needs, [docs/install.md](docs/install.md) the installer and how the
installers of a release are built, [docs/TODO.md](docs/TODO.md) what is left to do, and
[AGENTS.md](AGENTS.md) says how the repository is worked on.

The website of aildb, with the installers of a release and the
documentation for a person who uses them, is https://aildb.org; its
sources are [aildb-site](https://github.com/CristianosLeite/aildb-site).

aildb-desktop is distributed under the Apache License 2.0
([LICENSE](LICENSE)).
