+++
title = "Privacy policy"
description = "What personal data Family budget stores, why, on what grounds, for how long and who receives it."
template = "legal.html"

[extra]
updated = 2027-01-02
+++

This policy follows Russian Federal Law No. 152-FZ of 27 July 2006 "On Personal Data". A separate document is the [consent to the processing of personal data](@/consent.en.md): you give it before signing up or at your first sign-in.

## Who is responsible for the data

The personal data operator is the owner of Family budget: <mark data-var="LEGAL_OPERATOR_NAME">[TO FILL IN: full name]</mark>, address: <mark data-var="LEGAL_OPERATOR_ADDRESS">[TO FILL IN: address]</mark>, email: <mark data-var="CONTACT_EMAIL">[TO FILL IN: contact email]</mark>.

## What data, why and for how long

We store only what the purposes below require. If you delete your account earlier, the periods in "How to delete your data" apply.

### Sign-up and sign-in

- **Data:** email, name, time zone, language; an avatar if your sign-in account has one; your password as a hash, the second factor and sign-in keys (passkeys) if you set them up. The time zone, password and second factor are stored only by our Rauthy sign-in server; the app never receives them.
- **Whose:** users.
- **Grounds:** your consent (Art. 6(1)(1)).
- **Kept:** while you have an account.

### Personal budget

- **Data:** projects, accounts and balances, currencies and rates, categories, transactions with date, amount, description and receipt items, places, plans, limits, loans; app language and theme.
- **Whose:** users.
- **Grounds:** your consent (Art. 6(1)(1)).
- **Kept:** until you delete the project or your account. Deleted and archived records may stay in the project to preserve history until the project is deleted.

### Shared budget and invitations

- **Data:** a member's name, email and role, and who added a transaction. Anyone who opens an invitation link sees the project name and the name of the person who invited them.
- **Whose:** members of shared projects.
- **Grounds:** your consent (Art. 6(1)(1)).
- **Kept:** while you are a member of the project; after you leave, your name stays in that project's "People" archive until you delete your account. An invitation — 30 more days after it expires.

### People in the budget

- **Data:** names and name variants in the "People" section; who a purchase was for or who a loan is linked to.
- **Whose:** users and people close to them, who may not have an account.
- **Grounds:** your consent for your own data; for other people's data, the family's legitimate interest in keeping shared accounts (Art. 6(1)(7)). Add them only if the person doesn't mind; you can use a nickname instead of a name.
- **Kept:** until the project is deleted. You can archive a person and change the name, for example to a nickname.

### Transactions from bank SMS

- **Data:** the amount, date, account and description of the transaction, a mark that it came from an SMS, and the message number so it isn't recorded twice. The SMS is processed by a program on your computer; the app doesn't store the message text separately.
- **Whose:** users who connected this themselves.
- **Grounds:** your consent (Art. 6(1)(1)).
- **Kept:** the same as other transactions.

### API tokens and assistants

- **Data:** name, project, permissions, expiry, time of creation and last use, sign-in with a second factor; only a hash of the token is stored. For an assistant — which service it is and which project it can open.
- **Whose:** users who created a token or connected an assistant.
- **Grounds:** your consent (Art. 6(1)(1)).
- **Kept:** while you have an account; the record of access given to an assistant may stay in a shared project until that project is deleted.

### Security

- **Data:** IP address, browser, time of sign-ins and last activity; a log of sign-ins and failed attempts, members and roles, tokens, assistants' access and changes, and account deletion. Rauthy stores its own sessions, events and sign-in locations (IP and browser).
- **Whose:** users and anyone who tried to sign in.
- **Grounds:** the legitimate interest in protecting accounts (Art. 6(1)(7)).
- **Kept:** a session — up to 30 days, or 7 days without activity, and its record 30 more days; the log — one year. In Rauthy: sessions — up to 10 hours, events — 60 days, sign-in locations — while you have an account.

### Consent records

- **Data:** the account, the date and time of consent, the version and language of the text.
- **Whose:** users.
- **Grounds:** the operator's duty to prove consent (Art. 6(1)(2); Art. 9(3)).
- **Kept:** while you have an account.

### Requests

- **Data:** your email, name and what you write to us.
- **Whose:** people who write to us.
- **Grounds:** the duty to answer a request about data (Art. 6(1)(2)) or your consent expressed in the message.
- **Kept:** <mark data-var="LEGAL_MAIL_RETENTION">[TO FILL IN: how long correspondence is kept]</mark>.

We don't collect special categories of data — health, religion, political views — or biometrics. Please don't mention them in transaction descriptions.

## Cookies

Only essential ones. There is no advertising, analytics or third-party counters; visits are counted without personal data.

- **Sign-in:** the session — up to 30 days; a sign-in in progress — 10 minutes; the consent mark before the first sign-in — 3 days; an invitation and a request to re-enter the password — one day.
- **Settings:** the selected project and language — one year; the collapsed menu — in browser storage until you clear it.
- **Messages:** text such as "Saved" — one minute.
- **Rauthy sign-in server:** the session — up to 10 hours; a browser mark used to recognise a new device — 5 years; the second factor, language and password change.

## Who receives the data

We don't sell data or pass it to ad networks. The data is received by:

- **The hosting provider** — stores the app, the database and the sign-in server on our behalf: <mark data-var="LEGAL_HOSTING">[TO FILL IN: hosting provider, address]</mark>.
- **The email service** — delivers registration and password emails on our behalf; receives your email, name and the message text: <mark data-var="LEGAL_EMAIL_SERVICE">[TO FILL IN: email service, address, country]</mark>.
- **Members of your shared projects** — see the project's data, your name, email and role.
- **The Claude and ChatGPT assistants** — only if you connect them yourself; see below.
- **Public authorities** — only if the law requires it.

## Where data is stored and transfer abroad

The database is located here: <mark data-var="LEGAL_SERVER_LOCATION">[TO FILL IN: country and city of the server]</mark>. Backups outside the server: <mark data-var="LEGAL_BACKUP_LOCATION">[TO FILL IN: where copies are kept, country]</mark>.

Claude is a service of Anthropic and ChatGPT of OpenAI; both are in the USA. The USA isn't on the list of countries that Roskomnadzor considers to provide adequate protection of personal data. Until an assistant is connected, it receives nothing.

If you connect an assistant in "Assistants (MCP)", it will receive data of the chosen project in response to your requests: accounts and balances, transactions, categories, places, people's names, plans, limits, loans — and change them if you allow it. From then on the data is processed by the assistant's developer under your agreement with it and its policy. You can disconnect the assistant in the same place at any time; what it has already received is deleted in Claude or ChatGPT itself. If the project has other people's data, ask them first.

## How to delete your data

Open "Profile" → "Delete account" and confirm your email. If you can't sign in, write to us from the account's address.

- **Immediately**: your profile, personal projects with everything in them, sessions, API tokens and the consent record are deleted. The account on the sign-in server is deleted at the same time; if that fails, the app will tell you and we'll delete it manually.
- **Shared projects** stay with the other members along with the transactions; your name in "People" is erased, and a technical number remains instead of the account.
- **The security log** loses its link to you; the record of the deletion itself keeps the IP address and browser, without your name or email, for up to one year.
- **Backups** containing your data are deleted within 30 days at most.

If you withdraw consent in writing, we stop processing and delete the data within 30 days at most.

## How we protect data

- the connection to the site is always encrypted (HTTPS);
- passwords, sessions and API tokens are stored as hashes;
- the database can't be reached from the internet;
- backups are encrypted;
- everyone sees only their own projects and within their role; an owner can require a second factor;
- sign-ins and important actions are recorded in the security log.

If data leaks, we'll notify Roskomnadzor within 24 hours and report the results of the investigation within 72 hours.

## Your rights

You can find out which of your data we process, receive it, correct it, ask for it to be blocked or deleted, and withdraw your consent. You change your name in the profile and budget data in the app itself; for anything else, write to us. We'll reply within 10 working days.

If you believe your rights have been violated, you can complain to Roskomnadzor or go to court.

## Changes to this policy

A new version is published on this page with the update date. If the consent text changes, the app will ask for it again. If translations differ, the Russian text prevails.
