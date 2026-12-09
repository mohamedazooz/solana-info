"""Check that the local MCP HTTP service responds."""

import sys

import httpx


def main() -> int:
    try:
        response = httpx.get("http://localhost:8000/health", timeout=5)
        response.raise_for_status()
    except httpx.HTTPError as exc:
        print(f"FAIL: {exc}")
        return 1
    print(response.status_code)
    return 0


if __name__ == "__main__":
    sys.exit(main())
