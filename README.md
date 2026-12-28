# Algazel

Algazel is an experimental tool for cumulative research by people and software agents. The aim is to help the next investigator find relevant work, inspect its evidence, and decide which conclusions still apply.

Imagine finding a proof that a sort preserves the order of records with equal timestamps. Does that guarantee a customer will never see a duplicate across two pages? If the database returns tied rows in a different order on the second request, each sort can be stable and the customer can still see the same record twice.

Algazel aims to help researchers find both the earlier result and the assumption that matters for the new question.

## Status

The project is in early development. The planned command is `agz`. There is no installable release yet.

See [Contributing](CONTRIBUTING.md) for the development workflow. Algazel is licensed under the [Apache License, Version 2.0](LICENSE).
