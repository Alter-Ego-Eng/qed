# Services exposed by stereotypes, authentication required in the model (step 39)

Asked by the maintainer on 2026-12-14, during step 35. Today the lowering
exposes every concrete class as a REST resource (list, create, read, update,
delete, one operation per event, one per query), and the profile alone picks
how callers authenticate (`auth = "static-token"` locally, `"oidc"` in the
cloud). The model cannot say that an operation is offered as a web socket
stream or an MCP tool, that a class is internal, or that an operation needs
a second factor. The boilerplate (routes, handlers, schemas, sessions,
discovery documents, token checks) belongs to cartridges; what is exposed,
and how strongly it is protected, belongs to the model.

Plan:

- **39a. Exposure as stereotypes.** A stereotype on the UML element that is
  offered: `«exposed»` on a class (its resource), an operation, an event or
  a query, with the protocol as a tag (`«exposed» as rest`, `as web socket`,
  `as mcp tool`, `as grpc`, `as graphql`, `as message` on a queue topic). In
  the controlled language: `Expose the large orders query as an MCP tool.`,
  `Expose the Order events as a web socket stream.` An element without the
  stereotype is not offered, once a model uses it; a model that never
  does keeps today's default (every class as REST). UML's own elements are
  used where they fit: an interface (`A Shop service offers …`) groups what
  one endpoint exposes; a port with a provided interface is the deployment
  view of it.
- **39b. Protocols as cartridges.** Each protocol is a cartridge over the
  platform model, which gains the exposed elements and their protocol:
  REST (`rust-axum`, OpenAPI document generated), web sockets (a stream of
  an object's events, with the same authentication), MCP (tools from
  operations and queries, resources from classes, with the descriptions of
  the model as the tool descriptions), gRPC (`.proto` from classes and
  operations), GraphQL (schema from classes, associations and queries),
  messages (AsyncAPI document, a topic per event). The lowering stays the
  only place that decides; cartridges print.
- **39c. Authentication required in the model.** `Requires
  authentication.` on the model, an interface or an element, with the
  strength when it matters: `with a second factor` (MFA),
  `with a hardware key` (WebAuthn), `as a service` (client credentials,
  mTLS), `none` for a public element. The profile maps each requirement to
  a mechanism (OIDC with an `acr`/`amr` claim for a second factor, API keys,
  mTLS, signed sessions), and the cartridge generates the checks, the
  login and token flows, and the secrets as today. Step 36 adds who may
  call (roles); this step says how a caller proves who they are.
- **39d. Gates.** The model gate: a stereotype names an element that exists,
  a protocol that the element can take (an event stream needs a life cycle,
  an MCP tool an operation or a query with described parameters). The
  platform gate: every exposed operation has an authentication requirement
  or is declared public; a requirement the profile cannot meet (a second
  factor with static tokens) is refused, with the profile line to change;
  no element is reachable through two protocols with different
  requirements unless the model says so.
- **39e. Tests.** The end-to-end services tests call each exposed element
  through its protocol (an MCP client listing and calling tools, a web
  socket client following events) and check refusals: no credentials 401,
  a missing second factor 401 with the challenge, an element not exposed
  404.
- **39f. Review.** The review shows what a patch exposes or hides and how
  the protection changes, as a hazard when an element becomes public or
  loses a factor.

Relations: step 36 (roles and authorization) builds on 39c; step 38
(serialisation stereotypes) shares the stereotype and tag syntax, defined
once; step 30 (operations) runs the deployments.

Kept out: protocols without a published specification, and authentication
schemes implemented by hand in the generated code instead of a maintained
library.
