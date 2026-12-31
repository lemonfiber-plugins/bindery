"""Each behaviour taken out in turn: its test passes with it and fails, not failing to compile, without it."""
import os
import pathlib
import re
import subprocess
import sys

OUT = [
    ('crates/lemonfiber-core/src/app/admitting/signing_in.rs', 'Stands::OnlyInvited => Err(choose_first()),', 'Stands::OnlyInvited => Err(choose_first()).or(Ok(Some(Opened::Member(signed)))),', 'lemonfiber-core', 'a_one_time_code_opens_no_session'),
    ('crates/lemonfiber-core/src/app/admitting/signing_in.rs', 'Stands::NotKnown => Err(Caller::unconfirmed()),', 'Stands::NotKnown => Ok(Some(Opened::Member(signed))),', 'lemonfiber-core', 'somebody_it_cannot_be_told_of_is_not_let_in'),
    ('crates/lemonfiber-core/src/app/invite/reissuing.rs', 'if asked.asked != AskedWhere::Terminal {', 'if asked.asked != AskedWhere::Terminal && name.is_empty() {', 'lemonfiber-core', 'another_administrator_is_reset_at_the_command_line_alone'),
    ('crates/lemonfiber-core/src/app/admitting/caller.rs', 'ctx.admitting.sessions.ended_at(&id, at).await;', 'let _ = (&id, at);', 'lemonfiber-core', 'a_lost_device_ends_every_session_of_theirs_in_whichever_process'),
    ('crates/lemonfiber-core/src/accesses.rs', 'changed.is_some_and(|record| record.reaches_back) && !theirs', '!theirs', 'lemonfiber-core', 'nobody_took_up_an_offer_only_where_the_server_can_say_so'),
    ('crates/lemonfiber-core/src/app/invite/renewing.rs', 'if handed_over(ctx, server, page, member).await.is_none() {', 'if handed_over(ctx, server, page, member).await.is_none() && drawn.password().is_empty() {', 'lemonfiber-core', 'a_reset_the_service_is_not_told_of_changes_nothing'),
    ('crates/lemonfiber-core/src/app/invite/declining.rs', '.is_some_and(sends_on)', '.is_some_and(|status| sends_on(status) && status == 0)', 'lemonfiber-core', 'an_address_that_only_sends_browsers_on_is_not_handed_out'),
    ('crates/lemonfiber-core/src/app/invite/declining.rs', '(200..300).contains(&status).then_some(named)', '(200..600).contains(&status).then_some(named)', 'lemonfiber-core', 'a_name_that_serves_something_else_carries_no_link'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', 'if !runs_it && server.suspend', 'if server.suspend', 'lemonfiber-core', 'an_administrator_is_signed_out_and_never_switched_off'),
    ('crates/lemonfiber-core/src/app/invite/reissuing.rs', 'crate::keys::run::revoked_for(ctx, member).await.is_ok()', '!member.is_empty()', 'lemonfiber-core', 'a_reset_revokes_every_key_made_for_its_person'),
    ('crates/lemonfiber-core/src/accesses/trying.rs', 'if asked.by_hand && reaches', 'if reaches', 'lemonfiber-core', 'only_a_run_somebody_started_tries_anybody'),
    ('crates/lemonfiber-core/src/app/invite/making.rs', '    if server.withdraw(&member.id).await.is_ok() {\n        return refusal;', '    if !member.id.is_empty() {\n        return refusal;', 'lemonfiber-core', 'a_new_account_the_page_does_not_take_is_taken_back'),
    ('crates/lemonfiber-core/src/model/administrator_reset.rs', 'out.write_str("OncePassword(withheld)")', 'out.write_str(&self.0)', 'lemonfiber-core', 'a_debug_print_holds_no_password'),
    ('crates/lemonfiber-contract/src/client.rs', '            } => self.behind(', '            } if detail.is_empty() => self.behind(', 'lemonfiber-contract', 'an_operation_a_plugin_does_not_know_yet'),
    ('crates/lemonfiber-contract/src/client.rs', 'ahead(&asked, call.described, minor)', 'ahead(&asked, call.described, u32::MAX)', 'lemonfiber-core', 'a_service_is_asked_at_the_minors_its_manifest_declares'),
    ('crates/lemonfiber-core/src/plugin/reaching.rs', '    .map(|adapter| adapter.brought_by(filler.brought_by()))\n', '', 'lemonfiber-core', 'a_service_that_is_behind_is_named_by_the_plugin'),
    ('crates/lemonfiber-core/src/accesses/judging.rs', 'None if offers.cut_off(account) => Stand::Unsure,', 'None if offers.cut_off(account) => Stand::Out,', 'lemonfiber-core', 'by_the_name_of_one_cut_off_is_named_and_never'),
    ('crates/lemonfiber-core/src/household/run/claims.rs', 'Some(offer) if offer.unfinished => format!', 'Some(offer) if offer.unfinished && offer.code => format!', 'lemonfiber-core', 'an_invitation_that_was_cut_off_is_said_to_have_no_link'),
    ('crates/lemonfiber-core/src/household/run/claims.rs', '            .filter(|offer| !offer.unfinished)\n', '', 'lemonfiber-core', 'an_invitation_that_was_cut_off_is_said_to_have_no_link'),
    ('crates/lemonfiber-core/src/doctor/open_accounts.rs', '} else if invited {', '} else if invited && unsure.is_empty() {', 'lemonfiber-core', 'an_invited_account_of_which_it_is_not_known'),
    ('crates/lemonfiber-core/src/household/run.rs', '    let mut noted = Vec::new();', '    let mut noted = Vec::new();\n    let offers = offers.map(|mut held| {\n        for one in &accounts {\n            if let Some(began) = held.making.remove(&one.name.to_lowercase()) {\n                held.entry(one.id.clone()).or_insert_with(|| crate::invitation::Offer::begun(began));\n            }\n        }\n        crate::app::record::keep_beside(ctx, crate::invitation::RECORD, &held);\n        held\n    });', 'lemonfiber-core', 'reading_the_household_changes_nothing'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '            Whose::Remembered(account) => Err(Unswitched::Remembered(ended_here(ctx, account))),', '            Whose::Remembered(account) => {\n                if let Some(server) = self.server {\n                    let _ = server.suspend(&account.id).await;\n                }\n                Err(Unswitched::Remembered(ended_here(ctx, account)))\n            }', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '            Whose::Remembered(account) => Err(Unswitched::Remembered(ended_here(ctx, account))),', '            Whose::Remembered(_) => Err(Unswitched::Untold),', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '                Here::Remembered(ended_here(ctx, account)),', '                Here::Remembered(Ended { sessions: !account.id.is_empty(), watching: true }),', 'lemonfiber-core', 'a_name_on_record_ends_what_is'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '        Whose::Theirs { account, .. } | Whose::Remembered(account) => account,\n', '        Whose::Theirs { account, .. } => account,\n        Whose::Remembered(_) => return NOBODYS_KEYS,\n', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '        Whose::Theirs { account, .. } | Whose::Remembered(account) => account,\n', '        Whose::Theirs { account, .. } => account,\n        Whose::Remembered(_) => return NOBODYS_KEYS,\n', 'lemonfiber-core', 'a_name_on_record_ends_what_is'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', '(Some(_), Some(_)) => Whose::Several,', '(Some(_), Some(_)) if wanted.is_empty() => Whose::Several,\n        (Some((id, _)), Some(_)) => Whose::Remembered(Box::new(Member { id, ..Member::default() })),', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', 'of_keys(revoked.is_ok())\n}', 'of_keys(revoked.is_ok() || !account.id.is_empty())\n}', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/switching.rs', 'crate::screening::watching(ctx, &account.id);', 'crate::screening::watching(ctx, "");', 'lemonfiber-core', 'a_name_on_record_ends_only'),
    ('crates/lemonfiber-core/src/screening/tuned.rs', 'one.lapses = one.lapses.min(now);', 'one.lapses = one.lapses.max(now);', 'lemonfiber-core', 'a_member_let_go_has'),
    ('crates/lemonfiber-core/src/app/invite/going.rs', 'Stands::In if held.offers.cut_off(member) =>', 'Stands::In if held.offers.cut_off(member) && member.id.is_empty() =>', 'lemonfiber-core', 'given_a_way_in_only_by_a_reissue'),
    ('crates/lemonfiber-core/src/app/invite/making.rs', '            .all(|member| member.name.to_lowercase() != asked)', '            .all(|member| member.name.to_lowercase() != asked || !member.id.is_empty())', 'lemonfiber-core', 'found_after_a_making_without_an_answer'),
    ('crates/lemonfiber-core/src/app/invite/declining.rs', 'filler.brought_by().unwrap_or(&filler.id)', '&filler.id', 'lemonfiber-core', 'a_plugin_from_before_personal_links'),
    ('crates/lemonfiber-core/src/household/run.rs', '                member.entry = crate::model::MemberEntry::default();', '                member.name.shrink_to_fit();', 'lemonfiber-core', 'a_member_is_told_nothing_of_their_own_way_in'),
    ('crates/lemonfiber-core/src/invitation.rs', 'kept: been_in || !ours,', 'kept: been_in || (!ours && been_in),', 'lemonfiber-core', 'made_by_hand_and_reset_is_switched_off'),
    ('crates/lemonfiber-core/src/invitation.rs', 'kept: been_in || !ours,', 'kept: been_in || (!ours && been_in),', 'lemonfiber-core', 'made_by_hand_and_invited_is_switched_off'),
    ('crates/lemonfiber-core/src/invitation.rs', 'judged.outside.is_some() || offer', 'offer', 'lemonfiber-core', 'an_account_that_was_there_before_its_offer_is_kept'),
    ('crates/lemonfiber-core/src/invitation.rs', 'offer.sealed.is_some() && !offer.made', 'offer.sealed.is_some() && !offer.made && already.is_some()', 'lemonfiber-core', 'a_plugin_that_cannot_keep_an_account'),
    ('crates/lemonfiber-core/src/app/invite/offering.rs', 'made: made || before,', 'made: made && !before,', 'lemonfiber-core', 'an_account_made_for_an_invitation_is_removed'),
    ('crates/lemonfiber-core/src/app/invite/offering.rs', 'made: made || before,', 'made: before,', 'lemonfiber-core', 'an_account_made_for_an_invitation_is_removed'),
    ('crates/lemonfiber-core/src/app/invite/offering.rs', 'made: made || before,', 'made: made || before || !member.id.is_empty(),', 'lemonfiber-core', 'made_by_hand_taken_up_and_reset_again_is_kept'),
    ('crates/lemonfiber-core/src/app/invite/handing.rs', '.is_some_and(|begun| begun.made)', '.is_some_and(|begun| begun.made && !begun.unfinished)', 'lemonfiber-core', 'an_account_made_for_an_invitation_is_removed'),
    ('crates/lemonfiber-core/src/app/invite/declining.rs', 'keep: !offer.made,', 'keep: false,', 'lemonfiber-core', 'made_by_hand_and_reset_is_switched_off'),
    ('crates/lemonfiber-core/src/app/invite/declining.rs', 'if keeps && from_before_whose(filler)', 'if keeps && from_before_links(filler)', 'lemonfiber-core', 'a_plugin_that_cannot_keep_an_account'),
    ('crates/lemonfiber-core/src/app/invite/reissuing/refusals.rs', 'Unless this is finished by {}, lemonfiber takes the account back', '{} lemonfiber takes the account back', 'lemonfiber-core', 'a_reset_that_was_not_finished_says_when'),
    ('crates/lemonfiber-core/src/app/admitting/signing_in.rs', 'Stands::Unfinished => Err(reset_unfinished()),', 'Stands::Unfinished => Err(reset_unfinished()).or(Err(choose_first())),', 'lemonfiber-core', 'before_an_unfinished_reset_is_no_one_time_code'),
    ('crates/lemonfiber-core/src/app/admitting/signing_in.rs', 'Stands::Unfinished => Err(reset_unfinished()),', 'Stands::Unfinished => Err(reset_unfinished()).or(Ok(Some(Opened::Member(signed)))),', 'lemonfiber-core', 'before_an_unfinished_reset_is_no_one_time_code'),
    ('crates/lemonfiber-core/src/seed/run/decline.rs', '.then_some(LocksOf::Everybody)', '.then_some(LocksOf::Named { accounts: Vec::new() })', 'lemonfiber-core', 'it_may_take_over_everybodys_locks'),
    ('crates/lemonfiber-contract/src/ahead.rs', 'Some(since) => Some(Ahead::Added(Field { named, since })),', 'Some(since) => Some(Ahead::Added(Field { named, since })).filter(|_| minor > 9),', 'lemonfiber-contract', 'an_account_to_keep_is_sent_only_where'),
    ('crates/lemonfiber-core/src/app/history.rs', ', asking it to delete every file held for it', '', 'lemonfiber-core', 'an_ask_sent_to_a_curator_reads'),
    ('crates/lemonfiber/src/render/repair.rs', ', which is asked to delete every file held for it', '', 'lemonfiber', 'an_ask_taken_back_is_said'),
    ('crates/lemonfiber-core/src/app/putting_back.rs', '    deleting::allowed(ctx, at, agreed, &deletes)?;\n', '    let _ = deleting::allowed(ctx, at, agreed, &deletes);\n', 'lemonfiber-core', 'an_undo_that_deletes_files_is_refused'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', 'Agreed::Offer(answered) if *answered == stands => Ok(()),', 'Agreed::Offer(answered) if *answered == stands || !answered.is_empty() => Ok(()),', 'lemonfiber-core', 'a_yes_to_what_has_changed_since'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', 'matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")', "!answer.contains('~')", 'lemonfiber-core', 'whoever_is_present_is_asked'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', 'one.reference.clone(), one.said()', 'one.reference.clone(), one.title.clone()', 'lemonfiber-core', 'an_offer_is_another_once'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', 'Agreed::Unasked if ctx.asking.present() && consented(ctx, deleting) => Ok(()),', 'Agreed::Unasked if deleting.iter().all(|one| one.files.is_none()) => Ok(()),\n        Agreed::Unasked if ctx.asking.present() && consented(ctx, deleting) => Ok(()),', 'lemonfiber-core', 'files_that_cannot_be_counted'),
    ('crates/lemonfiber-core/src/app/putting_back.rs', '            deletes,\n            ..would_reverse(undos)', '            ..would_reverse(undos)', 'lemonfiber-core', 'a_rehearsed_undo_names_the_files_and'),
    ('crates/lemonfiber/src/render/repair.rs', 'if !report.deletes.is_empty() {', 'if !report.deletes.is_empty() && report.reversed.is_empty() {', 'lemonfiber', 'an_undo_says_how_many_files_go'),
    ('crates/lemonfiber-api/src/actions/named.rs', 'agreed: filled(offer).map_or(Agreed::Unasked, Agreed::Offer),', 'agreed: filled(offer).map_or(Agreed::Unasked, |_| Agreed::Unasked),', 'lemonfiber-api', 'an_undo_carries_its_offer'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', '|stands| stands.is_err() || stands.is_ok_and(|tally| tally.files == 0),', '|_| true,', 'lemonfiber-core', 'an_undo_waits_for_files_that_go_after_the_answer'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', '        Ok(tally) => Became::Kept {\n            files: tally.files as u64,\n            bytes: tally.logical,\n        },', '        Ok(_) => Became::Gone,', 'lemonfiber-core', 'files_a_curator_kept_are_said'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', '        if removed {', '        if removed || !asked.contains(&Undo { target: String::new(), action: Action::Unrepinned }) {', 'lemonfiber-core', 'files_are_not_said_to_be_gone_where'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', '        if held.as_ref().is_some_and(Vec::is_empty) {\n            continue;\n        }\n', '', 'lemonfiber-core', 'an_ask_nothing_was_fetched_for'),
    ('crates/lemonfiber-core/src/app/putting_back.rs', '    record.extend(deleted(&deletes, ctx.stamp()));\n', '    let _ = deleted(&deletes, ctx.stamp());\n', 'lemonfiber-core', 'files_a_curator_kept_are_said'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting/disk.rs', '        if resolved == root || !resolved.starts_with(&root) {\n            return Err(OUTSIDE);\n        }\n', '', 'lemonfiber-core', 'a_link_out_of_the_data_folder'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting/disk.rs', '        .all(|part| matches!(part, Component::Normal(_)));', '        .all(|part| matches!(part, Component::Normal(_)) || part == Component::ParentDir);', 'lemonfiber-core', 'files_that_cannot_be_counted'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting/disk.rs', '            if met > MOST {', '            if met > usize::MAX - MOST {', 'lemonfiber-core', 'a_count_ends_at_its_number'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting/disk.rs', 'tokio::time::timeout(LONGEST, counted', 'tokio::time::timeout(LONGEST * 9, counted', 'lemonfiber-core', 'a_count_ends_at_its_time'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting/disk.rs', '        if !at.iter().any(|other| resolved.starts_with(other)) {', '        if !at.contains(&resolved) {', 'lemonfiber-core', 'a_folder_a_file_and_one_within'),
    ('crates/lemonfiber-core/src/app/putting_back/deleting.rs', 'tokio::time::timeout(LOOKING, looking)', 'tokio::time::timeout(LOOKING * 9, looking)', 'lemonfiber-core', 'looking_for_what_became_of_files_ends'),
    ('crates/lemonfiber-plugin/src/refusing/readable.rs', '        offers(&at, &service.offers, &mut every);\n', '', 'lemonfiber-plugin', 'carries_a_character_a_diff_cannot_show'),
    ('crates/lemonfiber-plugin/src/refusing/stating.rs', '.chain(undescribed)', '.chain(undescribed.take(0))', 'lemonfiber-plugin', 'no_longer_than_a_description'),
    ('crates/lemonfiber-plugin/src/refusing/stating.rs', '.chain(undescribed)', '.chain(undescribed.take(0))', 'lemonfiber-plugin', 'holds_no_line_break_and_no_tab'),
    ('crates/lemonfiber-plugin/src/refusing.rs', '        stating::offered(service, found);\n', '', 'lemonfiber-plugin', 'what_a_service_cannot_say_it_offers'),
    ('crates/lemonfiber-plugin/src/conformance.rs', '(manifest != adapter).then(||', '(manifest != adapter && false).then(||', 'lemonfiber-plugin', 'an_adapter_offering_otherwise'),
    ('crates/lemonfiber-plugin/src/conformance.rs', '(manifest != adapter).then(||', '(manifest != adapter && false).then(||', 'lemonfiber-core', 'an_adapter_offering_otherwise'),
    ('crates/lemonfiber-adapter-kit/src/lib.rs', 'return refused(&withheld);', 'drop(withheld);', 'lemonfiber-adapter-kit', 'an_operation_the_adapter_withholds'),
    ('crates/lemonfiber-adapter-kit/src/testing/offering.rs', '(!answers).then(||', '(!answers && false).then(||', 'lemonfiber-adapter-kit', 'an_operation_offered_and_always_refused'),
    ('crates/lemonfiber-adapter-kit/src/testing/offering.rs', '    } else if !answers {', '    } else if !answers || answers {', 'lemonfiber-adapter-kit', 'withheld_or_newer_than_the_minor'),
    ('crates/lemonfiber-conformance/src/judging/stating.rs', 'Self::Unoffered => Some(UNOFFERED)', 'Self::Unoffered => None', 'lemonfiber-conformance', 'what_the_manifest_offers_is_what'),
    ('crates/lemonfiber-conformance/src/judging/stating.rs', 'Self::Unoffered => Some(UNOFFERED)', 'Self::Unoffered => None', 'lemonfiber-conformance', 'newer_than_the_declared_minor_and_not_offered'),
    ('crates/lemonfiber-conformance/src/judging/stating.rs', 'Self::Unshown { .. } => Some(SHOWN)', 'Self::Unshown { .. } => None', 'lemonfiber-conformance', 'what_the_manifest_offers_is_what'),
    ('crates/lemonfiber-conformance/src/judging.rs', 'verdict: if refused {', 'verdict: if refused && false {', 'lemonfiber-conformance', 'what_the_manifest_offers_is_what'),
    ('crates/lemonfiber-conformance/src/judging.rs', 'if read.answers == Some(false) => Some(why.clone())', 'if read.answers == Some(false) => Some(why.clone()).filter(|_| false)', 'lemonfiber-conformance', 'is_named_with_why'),
    ('crates/lemonfiber-conformance/src/judging.rs', '(is_declared && !is_known)', '(is_declared && !is_known && false)', 'lemonfiber-conformance', 'a_case_not_known_is_refused_beside'),
    ('crates/lemonfiber-conformance/src/judging/stating.rs', '&& !answered.contains(&asked(one))', '', 'lemonfiber-conformance', 'one_answered_case_shows'),
    ('crates/lemonfiber-bundled/build/conforming.rs', '.get("offers")', '.get("nothing")', 'lemonfiber-bundled', 'held_to_its_recordings_when_the_build'),
    ('crates/lemonfiber-bundled/tests/conforming.rs', '    "door",\n', '', 'lemonfiber-bundled', 'says_what_it_offers_but_for_the_ones_listed'),
    ('crates/lemonfiber/src/render/plugin/conformance.rs', 'offered, and no recording shows it: {why}', 'the recording answers it{why:.0}', 'lemonfiber', 'each_case_is_said_under_its_contract'),
    ('crates/lemonfiber-conformance/src/judging.rs', 'one.case.step && answers && !is_done', 'one.case.step && answers && !is_done && false', 'lemonfiber-conformance', 'a_step_is_done_and_what_follows'),
    ('crates/lemonfiber-conformance/src/judging/stepping.rs', 'stands.as_ref() != Some(&shows.value) && done', 'stands.as_ref() != Some(&shows.value) && false && done', 'lemonfiber-conformance', 'a_step_is_done_and_what_follows'),
    ('crates/lemonfiber-conformance/src/judging/stepping.rs', '&& done(one, shows.once)', '&& (done(one, shows.once) || true)', 'lemonfiber-conformance', 'a_step_is_done_and_what_follows'),
    ('crates/lemonfiber-contract/src/conformance.rs', '        .chain(steps(capability))\n', '', 'lemonfiber-contract', 'a_curator_is_shown_wanting_and_forgetting'),
    ('crates/lemonfiber-contract/src/conformance.rs', '            step.asks = posted_at(&step.asks, &root, &root, minor);\n', '            let _ = (&step.asks, &root);\n', 'lemonfiber-contract', 'a_step_posts_no_field_added_after'),
]
OUT = OUT[int(sys.argv[1])::4]


def ran(crate, test):
    more = ["--features", "lemonfiber-manifest/testing"] if crate == "lemonfiber-bundled" else []
    done = subprocess.run(
        ["cargo", "nextest", "run", "--color", "never", "-p", crate, *more, "-E", f"test({test})", "--no-fail-fast"],
        capture_output=True, text=True, check=False, env={**os.environ, "CARGO_TERM_COLOR": "never"})
    said = done.stdout + done.stderr
    return done.returncode, re.search(r"Summary \[.*\] +[1-9]\d* tests? run", said) is not None, said


wrong = []
for path, held, gone, crate, test in OUT:
    at = pathlib.Path(path)
    whole = at.read_text()
    name = f"{crate} {test} without {held.strip()[:60]!r}"
    if held not in whole:
        wrong.append(f"{name}: not in {path}")
        continue
    code, tested, said = ran(crate, test)
    if code or not tested:
        wrong.append(f"{name}: does not pass as it is\n{said[-2500:]}")
        continue
    at.write_text(whole.replace(held, gone, 1))
    code, tested, said = ran(crate, test)
    at.write_text(whole)
    red = code != 0 and tested
    print(("RED WITHOUT IT  " if red else "NOT RED         ") + name, flush=True)
    if not red:
        wrong.append(f"{name}\n{said[-2500:]}")
print("\n".join(wrong))
sys.exit(bool(wrong))
