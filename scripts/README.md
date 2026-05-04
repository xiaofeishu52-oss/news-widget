# Spike Scripts

These Python scripts probe each news source to verify it's reachable and parseable.
The output JSON files in `fixtures/` are committed and used by Rust unit tests in M2.

## Setup

```bash
cd scripts
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
```

## Run

```bash
python spike_hackernews.py
python spike_arxiv.py
python spike_kr36.py
python spike_aibase.py
python spike_aibotcn.py
```

Each script prints results and writes a fixture to `fixtures/<source>.json`.
HTML-source spikes also save the raw HTML to `fixtures/<source>_raw.html` so the
Rust selectors in M2 can be tested against an offline copy.
