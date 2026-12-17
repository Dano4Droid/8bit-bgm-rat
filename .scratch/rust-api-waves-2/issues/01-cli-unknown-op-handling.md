# 01: CLI unknown-op 404 handling

**What to build:** When the app answers a call with an HTTP error whose reply body read resets the connection (for example a 404 `unknown_operation` with `Connection: close` on Windows), the Python CLI retries the same request once with an explicit `Connection: close` header on a fresh connection and parses the retry's body. A recovered error envelope surfaces as the API failure with the app's code (`unknown_operation`, exit 1); if the retry also fails or the body is not a valid envelope, the existing `unreachable` verdict (exit 2) stands. The app's server behaviour is unchanged; this is CLI-only.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] An `HTTPError` whose body read raises `OSError`/`http.client.HTTPException` triggers exactly one retry of the same request, with `Connection: close` set on the retry request.
- [x] A recovered 404 envelope with `error.code = "unknown_operation"` is reported as that API failure and exits 1.
- [x] A retry whose body read also resets, or whose body is not a valid envelope, still reports `unreachable` and exits 2.
- [x] Tests stub both the SSL context factory and the URL opener (no live server, no fixed ports) and run through the CLI entry point, asserting exit codes, output, and the retry request's `Connection: close` header.
