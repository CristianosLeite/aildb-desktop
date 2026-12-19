# make             the executable, target/release/aildb-desktop. The
#                  engine is the library of aildb, which cargo
#                  fetches at the tag that Cargo.toml names, and its
#                  embedding engine is llama.cpp, which is compiled
#                  from its sources: it needs CMake, a C++ compiler and
#                  libclang
# make test        what a pull request must pass: the format of the
#                  sources, the lints and every test, once as the
#                  executable is distributed and once with the engine
#                  of the tests, and the same of the installer, the
#                  package of installer/, whose tests are compiled
#                  without its window but for the two of the window;
#                  no model file, no network, no display
# make shots [DIR=build/shots]
#                  every view, and every step of the installer, drawn
#                  without a display and written as a PNG file
# make dist [VARIANTS="cpu vulkan"] [REV=...] [NATIVE=1]
#                  the installer of a release for this system and
#                  machine, in build/dist, with the variants in it
#                  (tools/dist.sh); on Linux in a container
# make dist-check [MODEL=FILE] [IMAGE=...]
#                  that installer in a container without Rust, git
#                  and network: an installation, the commands it
#                  installed and its removal (tools/dist-check.sh)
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
	$(CARGO) clippy -p aildb-installer --all-targets --no-default-features -- -D warnings
	$(CARGO) test
	$(CARGO) test $(TESTING)
	$(CARGO) test -p aildb-installer --no-default-features
	$(CARGO) test -p aildb-installer --test wizard --test window --test window_model_there --test window_model_checked

shots:
	mkdir -p $(DIR)
	AILDB_GUI_SHOTS=$(abspath $(DIR)) $(CARGO) test $(TESTING) --test window --test window_preview --test window_media --test window_index_media
	AILDB_GUI_SHOTS=$(abspath $(DIR)) $(CARGO) test -p aildb-installer --test window --test window_model_there --test window_model_checked

.PHONY: all test shots dist dist-check

dist:
	sh tools/dist.sh

dist-check:
	sh tools/dist-check.sh
