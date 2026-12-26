# Feature Specification: Companion and Exercise Pictures

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `025-companion` | **Created**: 2026-12-26 | **Feature IDs**: F26, F27

**Input**: "level tính theo tuần; bổ sung thêm bạn đại diện cho con vật nào, từ chỉ số BMI và độ cải thiện khi tập đều đặn; con vật sẽ tiến hóa; nếu vượt qua ngưỡng sẽ thành con vật khác, hãy nhờ ChatGPT tạo 1 số con vật; bổ sung bài tập nên có hình ảnh hoặc video động tác do AI tạo."

This reopens "virtual pets", which Phase 7 had decided against.

## User Scenarios & Testing

### User Story 1 - A level that grows by the week (P1)

1. **Given** a week with workouts on two different days, **Then** the level is one higher, at once and only once for this week.
2. **Given** a week with fewer days, **Then** nothing is lost and nothing is said about it.

### User Story 2 - An animal that grows (P1)

1. **Given** height and weight, **Then** the first animal follows the BMI: squirrel (under 18.5), fox (18.5 to 22.9), raccoon (23 to 24.9), bear (25 and more). Without them it is the fox.
2. **Given** the first animal and a BMI that came closer to the normal range, **Then** the animal changes to that of the new range. It never changes back because the BMI moved away.
3. **Given** more good weeks, **Then** the animal grows in three stages, and after twelve good weeks another animal follows: wolf, tiger, dragon.
4. **Given** a new stage or animal, **Then** the training screen says so until it was looked at.

### User Story 3 - See how an exercise is done (P1)

1. **Given** a built-in exercise, **Then** its screen shows the start and the end position in turn, and lists and plans show a small picture. It works offline.
2. **Given** animations are removed in Android, **Then** both positions stand side by side.

## Requirements

- **FR-001**: Level, stage and animal MUST come from the records on the phone, by rules in Rust. Everything stays on the phone.
- **FR-002**: The app MUST NOT punish rest, reward training on more than two days a week, or reward losing weight with levels.
- **FR-003**: No animal is described as better or worse, and no text connects an animal with a body.
- **FR-004**: "Delete all" MUST empty what is kept about the animal. Clearing height and weight MUST forget the BMI range.
- **FR-005**: Pictures MUST be made for this app, be part of it, be marked as made by AI, and be looked at one by one before they ship.

## Success Criteria

- **SC-001**: All earlier tests pass.
- **SC-002**: On an emulator, two workout days raise the level, and the pictures move and can be stopped by the setting of Android.

## Out of scope

Showing the animal to friends, choosing an animal, films (the picture service has none), pictures for own exercises.
