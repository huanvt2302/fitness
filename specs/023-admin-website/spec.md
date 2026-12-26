# Feature Specification: Administration Website

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `023-admin-website`

**Created**: 2026-12-26

**Feature ID**: F24

**Input**: "Không setting AI trên điện thoại. Hãy tạo cho tôi 1 trang web về quản trị viên, và tôi sẽ setting AI trên trang web đó. Phía app sẽ sử dụng lại AI này."

This replaces decision C4 of the [design of Phase 8](../phase-8-design.md), which put the administration into the app, and is the approved exception to principle II of the constitution: one website, for administrators only.

## User Scenarios & Testing *(mandatory)*

Huan is an administrator. An is a signed-in person who is not.

### User Story 1 - Set up the AI on a computer (Priority: P1)

**Independent Test**: Open the page in a desktop browser against an invented AI service.

1. **Given** the page, **When** nobody is signed in, **Then** it shows only the sign-in with Google.
2. **Given** Huan signs in with the Google account of the app, **Then** the settings and the use are shown.
3. **Given** a new key, **When** Huan loads the models, chooses one, switches the AI on, saves and tests, **Then** the page says that it works, or why not, and phones can use the coach.
4. **Given** a saved key, **Then** only its last four characters are shown.
5. **Given** An signs in, **Then** the page says that this account is not an administrator and ends the session.

### User Story 2 - No AI settings on the phone (Priority: P1)

1. **Given** Huan uses the app, **Then** no screen asks for a service, key or model. While the coach is off, its screen points to the website.

### Edge Cases

- The session ends after an hour: the page asks to sign in again and forgets a typed key.
- Google's script is blocked: a text says so.
- The server has no `GOOGLE_CLIENT_ID`: the page does not exist.

## Requirements *(mandatory)*

- **FR-001**: Every value MUST go through the existing `/admin/ai` routes. The page MUST NOT decide who is an administrator.
- **FR-002**: The access token MUST stay in the memory of the page. The refresh token MUST NOT be used or kept.
- **FR-003**: The page MUST run only its own script and Google's sign-in, enforced by a content security policy without `unsafe` values for scripts. Styles inside the page are allowed, because Google's button needs them.
- **FR-004**: The sign-in MUST be bound to a nonce that is used once.
- **FR-005**: Signing out MUST end this session only. The phone stays signed in.
- **FR-006**: All texts in Vietnamese and English, light and dark, usable with a keyboard and at a width of 320 px.
- **FR-007**: The commands of the AI administration MUST be gone from the app.

## Success Criteria

- **SC-001**: The access matrix and all earlier tests pass.
- **SC-002**: The steps of story 1 work in a real browser against the local services.

## Out of scope

Managing people and reports, an own address, and several roles of administrators.
