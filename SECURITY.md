# Security policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub:
[Report a vulnerability](https://github.com/BenjaminLucier/choreography/security/advisories/new).
If you can't use GitHub, email benjaminlucier@gmail.com instead. Please don't
open a public issue or PR for a suspected vulnerability.

You can expect an acknowledgement within 3 working days. Fixes are coordinated
with you, and details are disclosed publicly once a fixed release is available,
or after 90 days at the latest.

## Scope

In scope: the code in this repository, in particular

- panics, hangs, unbounded memory use or unbounded task spawning through the
  public API;
- cancellation or timeout failing to drop the work it should stop, or dropping
  work it should keep running;
- errors that expose values captured by steps in unexpected places. Step names
  and error messages are included in errors by design.

This crate reads no files, makes no network requests and holds no secrets.
It does not sandbox the steps you write; they run with your process's
permissions.

Out of scope:

- Vulnerabilities in dependencies that don't affect this code. Report them
  upstream; fixes are picked up through Dependabot.

## Safe harbour

Good-faith research that follows this policy, avoids accessing other people's
data, and gives us reasonable time to fix issues will not be pursued by the
maintainers.
