# my-statements

Put your own real M-Pesa statement PDFs (and any exports from them) here for local testing.

Everything in this folder except this README is ignored by git, so it can never be
committed or pushed. Never move real statements anywhere else in the repo.

    cargo run -p mpesa-analyser -- my-statements/statement.pdf --export my-statements/out
