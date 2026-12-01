---
title: Introduction
weight: 1
---

Send signed webhooks from Laravel Rust apps. The package prepares each payload once, signs those bytes, and sends them through Laravel's native HTTP client. Failed deliveries return to Laravel's queue with a delay rather than holding a worker open.

JSON and binary raw bodies, stable delivery IDs, custom headers, HTTP verbs and synchronous delivery are supported. Listen to delivery events, choose retryable statuses, respect Retry-After, or replace the job, signer, backoff strategy, body serializer and event publisher.

Start with [installation and setup](installation-and-setup.md), then [send a webhook](sending-webhooks.md). No database models are installed or required.
