# make             the executable, target/release/aildb-desktop. The
#                  engine is the library of aildb, from a checkout of
#                  it beside this repository, ../aildb, and its
#                  embedding engine is llama.cpp, which is compiled
#                  from its sources: it needs CMake, a C++ compiler and
#                  libclang
# make test        what a pull request must pass: the format of the
#                  sources, the lints and every test, once as the
#                  executable is distributed and once with the engine
#                  of the tests, and the same of the installer, the
#                  package of installer/; no model file, no network,
#                  no display
# make shots [DIR=build/shots]
#                  every view drawn without a display and written as a
#                  PNG file
CARGO ?= cargo
DIR ?= build/shots
TESTING = --features fake-embedder

all:
	$(CARGO) build --release

test:
	$(CARGO) fmt --all --check
	$(CARGO) clippy --all-targets -- -D warnings
	$(CARGO) clippy --all-targets $(TESTING) -- -D warnings
	$(CARGO) clippy -p aildb-installer --all-targets -- -D warnings
	$(CARGO) test
	$(CARGO) test $(TESTING)
	$(CARGO) test -p aildb-installer

shots:
	mkdir -p $(DIR)
	AILDB_GUI_SHOTS=$(abspath $(DIR)) $(CARGO) test $(TESTING) --test window

.PHONY: all test shots
