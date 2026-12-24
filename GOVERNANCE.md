# Governance

## Today

James Conway ([@jamesconwaydev](https://github.com/jamesconwaydev)) started
Netweir, holds its copyright and makes the final call on decisions while the
project is small. Decisions happen in public, in issues, Discussions and
pull requests.

## Licensing

Netweir is licensed under the GNU Affero General Public License, version 3,
and is also offered under a commercial licence to companies that can't use
AGPL code. That's why contributors agree to the [CLA](CLA.md) once, before
their first pull request is merged. You keep the copyright in your work; the
CLA gives James Conway the licence needed to offer it both ways.

## How changes get in

Every change, including the maintainers' own, goes through a pull request
that passes CI on Linux, macOS and Windows and has an approving review from
the maintainer who didn't write it. Nothing is pushed straight to `main`. [CONTRIBUTING.md](CONTRIBUTING.md) lists the checks and what a pull
request needs.

## Maintainers

Anyone who contributes steadily and reviews other people's work can be
invited to become a maintainer. Once there are at least two maintainers,
pull requests need an approving review from a maintainer other than the
author.

The list of maintainers lives in this file:

- James Conway ([@jamesconwaydev](https://github.com/jamesconwaydev),
  james@netweir.com)
- foothillsdigital ([@foothillsdigital](https://github.com/foothillsdigital)),
  since December 2026

Both are admins of the repository, so either one can change its settings,
rulesets and access, and keep Netweir going if the other can't. Their
public signing keys are in
[`.github/allowed_signers`](.github/allowed_signers), and the release
workflow refuses a tag that isn't signed by one of them. Only repository
admins can create `v*` tags.
