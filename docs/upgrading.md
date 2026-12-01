---
title: Upgrading
weight: 9
---

Version 0.1.0 is the first Rust release. The API may change before 1.0. Pin an exact version when you need a fixed application contract.

Before changing a deployed job's name, fields, serialization or worker extension names, drain the existing queue or provide a migration strategy. Workers must contain every custom job and named backoff strategy that queued payloads reference. Restart long-lived workers after changing configuration or event publishers.
