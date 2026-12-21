# Spec Delta

## Purpose

Define how the system components talk to each other on the console: where each service publishes its state and takes requests, how formats are versioned and tested, and the single tool that reads and drives them all, with no central process.

## ADDED Requirements

### Requirement: Every channel is in one inventory
Every channel between components (state file, request FIFO or socket, event, game signal) SHALL be listed in one document with its writer, its readers, its path, its format and version, and when it exists.

#### Scenario: A channel missing from the inventory fails the check
- **WHEN** a path under `/run/lume/` or `/run/user/<uid>/lume/` is written or read by a component and is not in the inventory
- **THEN** the contract test suite fails and names the path and the component

### Requirement: One layout for service state and requests
A service channel created or migrated under this capability SHALL use `/run/lume/<service>/state` for its state and `/run/lume/<service>/cmd` for requests.

#### Scenario: A migrated service keeps the layout
- **WHEN** a service is migrated
- **THEN** its state is at `/run/lume/<service>/state` and its requests go to `/run/lume/<service>/cmd`

### Requirement: State files are whole and versioned
A state file SHALL be replaced atomically, never seen half written, and SHALL start with a `version <n>` line; a reader SHALL refuse a version it does not know.

#### Scenario: A reader never sees half a state
- **WHEN** a service writes its state while a reader reads it
- **THEN** the reader sees either the old state or the new one, whole

#### Scenario: An unknown version is refused
- **WHEN** a reader finds a state with a version it does not know
- **THEN** it treats the service as unavailable and logs the version once, without crashing

### Requirement: Requests never block the requester
A request SHALL be one line, and sending it SHALL never block the requester, also when the service is not running; the outcome SHALL show in the service's state or events, not as a reply on the request channel.

#### Scenario: Request with the service down
- **WHEN** a component sends a request and the service is not running
- **THEN** the send returns at once with "service not running" and nothing waits

### Requirement: Shared clients for every channel
Programs of the system written in Rust SHALL read and write every inventoried channel only through the shared clients; no program reads or writes those paths by hand.

#### Scenario: A hand-written path is caught
- **WHEN** a Rust program outside the shared clients names an inventoried path
- **THEN** the contract test suite fails and names the program and the path

### Requirement: Contract tests on both sides
Every frozen format SHALL have tests on the writer side and on the reader side that parse the same sample lines, so that a change on one side without the other fails the tests.

#### Scenario: Writer changes a field alone
- **WHEN** a writer changes the meaning or name of a field and the reader is not updated
- **THEN** the contract tests fail before any build

### Requirement: One console tool for state, events and requests
The console SHALL have a command that prints the state of every inventoried service, follows events and state changes live, and sends any request a service accepts, with no resident process.

#### Scenario: Status of every service
- **WHEN** the user runs the status command on the console
- **THEN** it prints one block per service with its state, or "not running", in well under a second

#### Scenario: Following changes live
- **WHEN** the user runs the watch command and a service changes its state or logs an event
- **THEN** the change is printed within one second, without polling in a loop

#### Scenario: Sending a request
- **WHEN** the user sends a request the service accepts
- **THEN** the request reaches the service and the command says how to see its outcome

### Requirement: No central process and no boot cost
The integration SHALL add no process that is always running and nothing to the boot path; with the console idle it SHALL cost no CPU.

#### Scenario: Idle console
- **WHEN** the console is idle in the launcher
- **THEN** no process added by this capability is running and boot time is within the noise of the build before it

### Requirement: Migration keeps both sides in step
A channel that changes path or format SHALL change on the writer and every reader in the same build, and an old card or an old build on the other console SHALL NOT leave a component reading a format it does not know without a clear log line.

#### Scenario: Mixed builds on two linked consoles
- **WHEN** two consoles with builds on either side of a migration link
- **THEN** each one either understands the other or logs the version mismatch and refuses, never misreads
