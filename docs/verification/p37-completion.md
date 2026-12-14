# P37 completion: geometry objects, 3D coordinates and measurement annotations (bounded)

Roadmap scope: "참조 기반 점·선·평면·centroid·normal과 거리·각도·dihedral 주석을 구현한다. 3D 좌표와 2D 투영·장면 위치를 구분하고 orbital 그림의 기하를 지원한다." Acceptance: "파생 객체의 원자/점 참조·degenerate 입력·단위·변환·bounds를 검사한다. 3D 좌표 입력/보존과 3D 구조 생성 엔진의 구현 여부를 별도로 표시한다."

Closed with documented limits on 2026-12-14, within the scope documented in the docs/CONTRACT.md sections tagged P37 S1a–S4b. Delivered by eleven slices, #335 to #345. Last delivery #345 (`9563fdbc`); main CI run 49208116937 succeeded.

**No 3D structure generation engine is implemented.** Chemifree stores, edits, imports, exports and measures 3D coordinates that a user or a file supplies. It generates none: there is no embedding, conformer search, minimisation, constraint solving, 3D viewer or deriving of 3D from the 2D drawing.

## Slices

- #335 S1a: stored `xyz`, `set_atom_coordinates_3d`, MOL/SDF 3D (native v38).
- #336 S1b: CDXML and CDX 3D coordinates.
- #337 S1c: web 3D status and X/Y/Z form.
- #338 S2a1: `geometry` kind, `add_geometry`/`update_geometry`, `document.geometry_inspect` (v39).
- #339 S2a2: geometry marks in SVG, PNG, PDF and the web canvas.
- #340 S2b: web Geometry card and canvas selection.
- #341 S3a: `measurement` kind and values (v40).
- #342 S3b: measurement drawing.
- #343 S3c: web Measurement card and canvas selection.
- #344 S4a: `place_orbital`.
- #345 S4b: web Place orbital card.

## Decisions

Planned on 2026-12-12 with two independent advisors (Opus, Sonnet); the user chose where they disagreed.

User choices:
- 3D coordinate storage comes first (2026-12-12); 2D transforms never change stored `xyz`, and the 2D drawing is not a projection.
- A plane, normal or dihedral without stored 3D coordinates is refused (`geometry_needs_3d`).
- Orbitals are placed by a one-shot command with a direction plus an offset angle, and a separate web card.
- One `geometry` scene kind is evaluated in 2D and 3D; plane and normal are small markers in 2D; the scene clipboard refuses geometry.
- A measurement label shows the 3D value first, else the 2D value marked ` (2D)`.

Agreed by the advisors: measurement values are live and never stored; a degenerate basis is stored and reported as a state; deleting a referenced object uses `reference_in_use`; CDXML and CDX 3D scale is 20 pt = 1 Å with Y and Z negated (REA analysis); a measurement is not a constraint; the kinds and the 1.523 Å bond length follow REA as a behaviour description, with independent design.

## How the scope is read

| Scope item | Reading |
|---|---|
| Points | An atom placement, or a `centroid`, `point_at_distance` (Å along A to B) or `point_at_fraction` object. Evaluated live in 2D (scene points) and in 3D (stored `xyz`). |
| Lines | A `line` object: total-least-squares fit through 2 to 64 points, signed so the last point projects after the first. Never a basis of another geometry object or measurement. |
| Planes | A `plane` object through 3 to 64 points (centroid and smallest covariance eigenvector). 3D only; needs stored `xyz` on every basis atom at add time and one placement. |
| Centroid and normal | `centroid` is the mean of 2 to 64 points; `normal` is `[point, plane]`, the foot of the perpendicular with the plane's unit normal. Normal is 3D only. |
| Distance, angle, dihedral | `measurement` objects over atoms and points, lines and planes. Distance in Å, angles in degrees, IUPAC signed dihedral in (-180, 180]. Live, never stored. A dihedral needs 3D coordinates. |
| 3D coordinates versus 2D projection and scene position | Stored `xyz` is per placement, in Å, beside the 2D position. The 2D position (pt) is the drawing; neither is derived from the other and 2D edits leave `xyz` unchanged. |
| Orbital geometry | `place_orbital` adds an ordinary orbital at an atom or point's 2D position with an angle from a point or line direction plus an offset. No stored link; plane and normal are not directions. |
| 3D input and preservation | Set or clear by command and in the web; kept by MOL/SDF V2000 and V3000, CDXML, CDX, the native format, the graph clipboard, page duplicate and Save as copy. SMILES reports `coordinates_3d_not_written`. |

## Criterion → evidence

Rust tests are under `crates/application/tests` ("app") or `crates/providers/tests` ("prov"); web checks are the `scripts/web-*-client-check.mjs` files (part of `npm run test:client`) and the browser checks run by `test:browser:*`.

| Criterion | Evidence |
|---|---|
| Atom and point references | app `geometry_commands.rs`: `add_every_kind_stores_the_view_keys_and_values`, `refused_commands_name_their_reason_and_leave_the_document_unchanged`, `an_object_reference_to_an_atom_command_is_refused`, `delete_of_a_basis_target_is_refused_with_reference_in_use`; app `measurement_commands.rs`: `add_accepts_every_form_and_keeps_the_basis_order`, `a_centroid_named_by_its_command_index_is_a_valid_point`, `an_atom_named_twice_after_resolution_is_a_duplicate`, `refusals_name_measurement_invalid_for_arity_roles_and_references`, `delete_of_a_basis_target_is_refused_with_reference_in_use`; app `orbital_placement.rs`: `dollar_n_in_one_transaction`, `at_targets`, `direction_kinds_and_line_sign`. |
| Reference storage and replay | app `geometry_commands.rs`: `undo_redo_and_replay_restore_geometry_exactly`; app `measurement_commands.rs`: `undo_and_redo_restore_each_measurement_edit_exactly`; prov `geometry_format.rs`: `v40_round_trips_every_geometry_kind_in_current_state_and_history`, `history_cannot_change_a_geometry_objects_basis_or_kind`, `a_chain_eight_deep_loads`; prov `measurement_format.rs`: `v40_round_trips_every_measurement_kind_in_current_state_and_history`, `history_cannot_change_a_measurements_basis`; app `orbital_placement.rs`: `no_link_after_placing`, `save_reopen_ordinary_orbital`. |
| Degenerate input | app `geometry_inspect.rs`: `needs_3d_follows_the_stored_coordinates_of_the_basis_and_returns_when_they_are_set_again`, `mixed_instances_are_reported_in_3d_only`, `the_tolerance_is_one_millionth_in_the_evaluation_unit_on_each_side`, `every_number_in_every_reply_is_finite`; app `measurement_inspect.rs`: `coincident_and_collinear_states_follow_the_rule_of_each_kind`, `a_dihedral_with_coincident_middle_atoms_is_coincident_not_collinear`, `a_basis_that_is_not_ok_is_basis_degenerate_before_the_vertex_rule`, `a_zero_distance_is_an_ok_value_in_both_spaces`, `every_number_in_a_reply_with_degenerate_measurements_is_finite`; app `geometry_commands.rs`: `a_plane_whose_atom_lost_its_coordinate_refuses_a_normal`; app `orbital_placement_refusals.rs`: `refusal_table_refuses_every_row_and_keeps_the_state`, `a_direction_just_above_the_threshold_is_accepted`. |
| Degenerate drawing | app `geometry_draw.rs`: `a_point_centroid_or_line_that_is_not_ok_in_2d_has_no_entry`, `a_geometry_object_without_marks_is_no_page_unit_and_no_pdf_loss`; app `measurement_draw.rs`: `near_zero_dihedral_is_unsigned`, `dihedral_na_keeps_its_connector`, `straight_and_zero_arm_angles_anchor_above_v`. |
| Units (Å, degrees, pt) | app `measurement_inspect.rs`: `units_follow_the_kind_in_every_state`, `a_two_dimensional_distance_is_pt_over_the_bond_length_times_1_523`, `a_three_dimensional_distance_is_the_stored_length_and_is_not_rounded`, `vertex_angles_are_unsigned_and_lie_in_0_to_180_degrees`, `line_and_plane_angles_are_acute_in_both_spaces`, `the_iupac_dihedral_is_signed_by_the_right_hand_rule_and_never_minus_180`; app `geometry_inspect.rs`: `point_at_distance_in_3d_takes_the_angstrom_fraction_and_2d_reuses_it`, `point_at_distance_without_coordinates_scales_the_bond_length_in_2d_and_follows_the_setting`; app `coordinates_3d_cdxml_cdx.rs`: `import_axis_mapping_and_positive_zero`; app `orbital_placement.rs`: `cardinal_and_diagonal_directions`, `offset_wraps_and_no_direction`. |
| Transforms: geometry and measurements are skipped, never moved | app `geometry_commands.rs`: `move_objects_of_a_geometry_object_alone_is_no_edit`, `transform_and_arrangement_leave_geometry_records_identical`, `selection_scope_lists_a_geometry_object_without_positions_or_graphics`; app `measurement_commands.rs`: `moves_and_transforms_leave_a_measurement_record_unchanged`, `arrangement_skips_a_measurement_root_and_refuses_a_group_holding_only_measurements`, `selection_scope_lists_a_measurement_without_positions_or_graphics`; app `measurement_inspect.rs`: `two_dimensional_transforms_move_only_the_two_dimensional_value`, `a_whole_instance_transform_changes_neither_value`. |
| Transforms: `xyz` is unchanged by 2D transforms and edits | app `coordinates_3d_edit.rs`: `two_d_edits_keep_xyz`; app `geometry_inspect.rs`: `two_dimensional_moves_change_only_the_two_dimensional_evaluation`; app `measurement_inspect.rs`: `clearing_a_coordinate_changes_only_the_3d_state`. |
| Bounds | app `geometry_draw.rs`: `each_entry_ink_is_its_marks_grown_by_0_4_pt_and_the_view_box_holds_it`; app `measurement_draw.rs`: `view_box_holds_connector_and_label`, `label_box_and_font_follow_settings`; value bounds: app `geometry_commands.rs` `boundary_values_are_accepted`, app `measurement_commands.rs` `label_offset_and_colour_bounds_are_enforced`, `a_label_offset_outside_the_float_range_is_a_malformed_request`, app `coordinates_3d_edit.rs` `bounds_are_inclusive` and `non_finite_values_are_refused_by_the_type`, app `orbital_placement_refusals.rs` `a_position_beyond_the_coordinate_bound_is_refused_without_a_reason`; the object limit: `measurement_commands.rs` `a_measurement_counts_toward_the_scene_object_limit`, `orbital_placement_refusals.rs` `a_placement_beyond_the_scene_object_limit_is_refused`. |
| Page units and export regions | app `geometry_draw.rs`: `geometry_roots_are_page_units_by_their_ink`, `a_selection_of_geometry_exports_its_ink_region`; app `measurement_draw.rs`: `page_units`, `export_regions`, `png_and_pdf_follow_svg`; app `measurement_commands.rs`: `an_export_region_of_only_a_measurement_is_region_empty`, `a_measurement_on_a_page_draws_and_adds_no_loss`. |
| Drawing and golden output | app `geometry_draw.rs`: `each_kind_draws_its_marks_in_page_coordinates`, `svg_writes_each_geometry_as_a_round_capped_0_8_pt_group`, `geometry_goldens_match`, `model_ids_follow_the_slice`; app `measurement_draw.rs`: `distance_points_2d_and_3d`, `tie_rounding_is_half_even`, `svg_markup_and_colour`, `goldens_match`; web `web-geometry-client-check.mjs`, `web-measurement-client-check.mjs`, `web-orbital-client-check.mjs`; browser `web-geometry-draw-check.mjs`, `web-measurement-draw-check.mjs`. |
| 3D coordinate input | app `coordinates_3d_edit.rs`: `set_reads_back_in_both_view_places`, `duplicate_entries_refuse_the_command`, `unknown_ids_refuse_the_whole_command`, `null_clears_only_that_atom`, `identical_values_are_a_no_op`; web `web-coordinates-3d-client-check.mjs` and browser `web-coordinates-3d-check.mjs` (X/Y/Z form, Apply, Clear). |
| 3D preservation: MOL/SDF | app `coordinates_3d_interchange.rs`: `import_keeps_3d`, `a_2d_record_of_zeros_stores_none`, `z_beyond_the_bound_refuses_the_import`, `export_all_writes_3d`, `export_partial_writes_2d`, `export_none_is_unchanged`, `round_trip_keeps_xyz`, `own_3d_export_reads_back_without_a_source_header_loss`, `three_d_blocks_stay_refused`, `precision_is_reported`. |
| 3D preservation: CDXML and CDX | app `coordinates_3d_cdxml_cdx.rs`: `import_stores_xyz_all_partial_none`, `export_round_trip_writes_xyz_without_3d_loss`, `exports_without_xyz_are_byte_identical`, `cdx_export_beyond_int32_refuses_naming_3d`, `cdx_rounding_of_3d_needs_precision_consent`, `native_v40_save_of_imported_3d_cdxml`; prov `coordinates_3d_codec.rs`: `cdx_reads_node_3d_position_in_z_y_x_order`, `cdx_writes_node_3d_position_in_z_y_x_order`, `cdxml_cdx_cdxml_keeps_point3d`, `node_3d_position_on_other_objects_stays_opaque`. |
| 3D preservation: native, copies and other formats | prov `coordinates_3d_format.rs`: `writes_every_state_and_round_trips`, `no_xyz_writes_no_key`, `malformed_v38_is_refused_untouched`, `v30_to_v37_forbid_the_keys`, `worst_case_fits_the_persistence_weight`; app `coordinates_3d_edit.rs`: `copy_and_paste_keep_xyz`, `copy_without_xyz_stays_version_1`, `page_duplicate_keeps_xyz_on_the_copies`, `save_as_copy_keeps_xyz`, `delete_atoms_drops_only_the_deleted_xyz`; app `coordinates_3d_interchange.rs`: `smiles_reports_not_written`, `image_exports_are_unchanged`. |
| Geometry and measurements in copies and other formats | app `geometry_commands.rs`: `scene_clipboard_refuses_a_geometry_object_and_a_group_holding_one`, `page_duplicate_copies_geometry_resting_on_copied_atoms_only`, `save_as_copy_keeps_every_geometry_object`, `interchange_exports_report_geometry_as_a_scene_object_loss`; app `measurement_commands.rs`: `scene_clipboard_refuses_a_measurement_by_its_first_basis_entry`, `save_as_copy_keeps_the_measurement_id_and_fields`, `interchange_exports_report_a_measurement_as_a_scene_object_loss`. |
| Orbital placement | app `orbital_placement.rs`: `ordinary_record_and_bounds`, `earlier_move_is_seen`, `two_d_only`, `undo_redo_replay`, `reply_and_catalog`; app `orbital_placement_refusals.rs`: `placement_checks_run_in_the_documented_order`, `orbital_field_checks_keep_the_orbital_invalid_code`, `malformed_placements_are_invalid_requests`; web `web-orbital-place-client-check.mjs` and browser `web-orbital-place-check.mjs`. |

## Documented limits (not done)

- No 3D structure generation, conformer search, minimisation or constraint solving; no 3D viewer; 3D is never derived from 2D, and 2D is never derived from 3D.
- No CDXML geometry import: CDXML and CDX geometry or constraint objects are not read as geometry objects or measurements, and exports report geometry and measurements as the `scene_object` loss. Molfile wedges and the stereo consent check still use the 2D geometry; no 3D chirality is derived.
- The CDXML and CDX axis orientation (Y and Z negated, 20 pt = 1 Å) follows the REA analysis and is unverified against a real ChemDraw file with a node 3D position.
- No scene clipboard for geometry and measurements: copy and cut are refused with `clipboard_scene_reference_unsupported`; only Page duplicate and Save as copy carry them.
- A stored `xyz` can disagree with a mirrored or rotated 2D drawing, by decision; nothing reconciles them.
- A measurement is a live annotation and not a constraint; it does not move atoms.
- The measurement label is not draggable; its position is edited as a `label_offset` in the form.
- Selection order is lost after an edit: the web re-adopts the selection in document order, so a vertex or dihedral order chosen before an earlier edit has to be clicked again.
- The JS `toFixed` and the Rust rounding (half to even, `tie_rounding_is_half_even`) can differ in the last digit on exact binary ties where the web formats a value itself, such as the value rows of the measurement form; the canvas label draws the Rust text as given.
- `point_at_distance` has a 2D value that uses the 3D fraction when its 3D state is `ok`, otherwise it scales by the document bond length; the two can differ from a pure 2D reading (CONTRACT S2a1, restated in S4a).
- The orbital tool and Place card do not snap to atoms; a placed orbital stores no link to its target and does not follow later moves; plane and normal are not orbital directions; the Place orbital, Geometry and Measurement cards take atoms from the active placement only.
- A measurement with no 2D layout has no canvas hit target and is reached through the Scene list.
