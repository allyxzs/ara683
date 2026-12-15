# ARA 683 — Simulador de Webhooks
.PHONY: build test demo serve grafico assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara683 demo

serve: build
	./bin/ara683 serve

grafico: build
	./bin/ara683 grafico assets/grafico.svg

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara683 grafico /tmp/grafico-683.svg
	diff assets/grafico.svg /tmp/grafico-683.svg
	./bin/ara683 demo > /dev/null
	./bin/ara683 simular exemplo/eventos.json > /dev/null
	./bin/ara683 validar exemplo/validar.json > /dev/null

clean:
	cargo clean
