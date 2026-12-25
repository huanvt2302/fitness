//! Entry points for `CoreBridge.kt`.

// JNI finds these functions by their exported names, which requires `no_mangle`.
#![allow(unsafe_code)]

use std::path::Path;

use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::jstring,
};

use crate::{bridge, core};

fn text(env: &mut JNIEnv<'_>, value: &JString<'_>) -> String {
    env.get_string(value).map(Into::into).unwrap_or_default()
}

/// Null only when Java has no memory left for the reply.
fn reply(env: &JNIEnv<'_>, value: &str) -> jstring {
    env.new_string(value).map_or(std::ptr::null_mut(), JString::into_raw)
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_recorderAppend<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    session: JString<'a>,
    samples: JString<'a>,
) -> jstring {
    let (dir, session, samples) = (text(&mut env, &dir), text(&mut env, &session), text(&mut env, &samples));
    reply(
        &env,
        &bridge::answer(async {
            bridge::append(core::for_service(Path::new(&dir)).await?, &session, &samples).await
        }),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_recorderCommand<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    session: JString<'a>,
    command: JString<'a>,
) -> jstring {
    let (dir, session, command) = (text(&mut env, &dir), text(&mut env, &session), text(&mut env, &command));
    reply(
        &env,
        &bridge::answer(async {
            bridge::command(core::for_service(Path::new(&dir)).await?, &session, &command).await
        }),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_recorderCurrent<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
) -> jstring {
    let dir = text(&mut env, &dir);
    reply(&env, &bridge::answer(async { bridge::current(core::for_service(Path::new(&dir)).await?).await }))
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_remindersRebuild<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    zone: JString<'a>,
) -> jstring {
    let (dir, zone) = (text(&mut env, &dir), text(&mut env, &zone));
    reply(
        &env,
        &bridge::answer(async {
            bridge::rebuild_reminders(core::for_service(Path::new(&dir)).await?, &zone).await
        }),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_widgetRead<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    zone: JString<'a>,
) -> jstring {
    let (dir, zone) = (text(&mut env, &dir), text(&mut env, &zone));
    reply(
        &env,
        &bridge::answer(async {
            bridge::read_widget(core::for_service(Path::new(&dir)).await?, &zone).await
        }),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_reminderShow<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    zone: JString<'a>,
    alarm: JString<'a>,
) -> jstring {
    let (dir, zone, alarm) = (text(&mut env, &dir), text(&mut env, &zone), text(&mut env, &alarm));
    reply(
        &env,
        &bridge::answer(async {
            bridge::show_reminder(core::for_service(Path::new(&dir)).await?, &zone, &alarm).await
        }),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_fluxion_fitnesscircle_platform_CoreBridge_reminderAnswer<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    dir: JString<'a>,
    zone: JString<'a>,
    alarm: JString<'a>,
    answer: JString<'a>,
) -> jstring {
    let (dir, zone, alarm, answer) =
        (text(&mut env, &dir), text(&mut env, &zone), text(&mut env, &alarm), text(&mut env, &answer));
    reply(
        &env,
        &bridge::answer(async {
            let core = core::for_service(Path::new(&dir)).await?;
            bridge::answer_reminder(core, &zone, &alarm, &answer).await
        }),
    )
}
