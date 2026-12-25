# make: compile everything into bin/.   make test: the tests of test.sh (some minutes)
CXX ?= c++
CXXFLAGS ?= -O3 -std=c++17 -march=native
RUSTC ?= rustc
RUSTFLAGS ?= -C opt-level=3 -C target-cpu=native
CPP = proof proof_fast list19 all19f big19f table_test
COMMON = cpp/proof.cpp cpp/proof_fast.cpp cpp/common.h cpp/common_fast.h

all: $(CPP:%=bin/%) bin/proof_rs bin/games_c bin/games_r
bin/%: cpp/%.cpp $(COMMON) | bin
	$(CXX) $(CXXFLAGS) -pthread -o $@ $<
bin/games_c: games/games_c.cpp cpp/proof.cpp | bin
	$(CXX) $(CXXFLAGS) -pthread -o $@ $<
bin/proof_rs: $(wildcard rust/*.rs) | bin
	$(RUSTC) $(RUSTFLAGS) -A warnings -o $@ rust/main.rs
bin/games_r: games/games_r.rs $(wildcard rust/*.rs) | bin
	$(RUSTC) $(RUSTFLAGS) -A warnings -o $@ games/games_r.rs
bin:
	mkdir -p bin
test: all
	./test.sh
clean:
	rm -rf bin
.PHONY: all test clean
