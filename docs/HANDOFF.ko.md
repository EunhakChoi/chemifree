# Chemifree 새 세션 인계

## P90 S1: 웹 한국어·영어와 화면 정리 (TU)

사용자 지시(2026-12-15)로 P43 S4 전에 끼워 넣은 트랙 TU의 첫 PR. 결정은 roadmap P90 note. 서비스: preferences `ui.language`(system|en|ko, 쓰기에서 생략하면 유지, 모르는 값 422, null 400 invalid_json, reset은 system, 저장 파일은 system이면 생략·형식 번호 2 그대로). 웹: `apps/web/src/lib/i18n`(en.ts 키 기준, ko.ts 누락 시 typecheck 실패, `useT()`, 브라우저 첫 언어의 주 태그가 ko면 한국어), 상단 우측 언어 선택·밝게/어둡게 토글(충돌 시 한 번 재시도, 누른 순간의 반대 테마를 씀), 셸·헤더·런타임 카드·작업 공간 헤더·도구줄·탭 이름·Preferences·Document style 트리거·초안 상태 줄·캔버스 도움말·레이아웃 거절 번역. 사이드 카드는 탭 4개(검사·파일·배치·장면, keepMounted). 캔버스 최소 높이 max(30rem, 100svh−36rem): 900 px 창에서 캔버스 아래쪽은 접힘선보다 약 150 px 아래(위쪽 소개 영역 때문). 남은 것: 나머지 카드 본문·대화상자 번역(S2~), CapabilitiesCard의 서비스 데이터는 영어. 시험: `apps/api/tests/preferences_language.rs`, `scripts/web-i18n-client-check.mjs`, `scripts/browser-i18n-check.mjs`(`test:browser:i18n`).

## P43 S3: 융합 고리 배치 (T4)

`layout.structure`(미리보기와 적용)가 S2 계획이 RegularCore인 융합 시스템을 정다각형으로 배치한다. `crates/domain/src/layout/fused.rs`(시스템 거절·준비), `fused_frame.rs`(코어부터 peel 역순으로 공유 결합 위에 정다각형, 결합 길이 1e-9 pt·원자 겹침 검사), `fused_unit.rs`(시스템을 P42 사슬 트리의 고리 단위 하나로). 모델 `chemifree-chain-layout-3`, 고리 행에 `system`·`kind`(core/fused)·`peel_index`(빌드 위치). 새 거절 `ring_core_not_regular`(다중 고리 NotRegular, 기하 검사 실패, 계획이 시스템 고리의 진부분집합만 다루는 경우 — cubane), `ring_analysis_failed`. `fused_ring_in_layout_set`은 브리지·다중 결합 겹침과, S4까지는 central reduction 후보 시스템에만. 단일 고리는 P42 그대로(cyclooctyne). planner는 성분 전체 그래프를 받아 고리 밖 치환기도 센다. 새 질문 지점: 시스템·peel 단계·구성 고리마다. Chemifree 정책(REA에 없음): peel 고리는 앵커 결합을 가진 빌드된 고리의 중심 반대쪽. 200개 SMILES 가져오기 digest 고정값을 바꿨다(나프탈렌 조각이 이제 배치됨). 시험: `crates/domain/tests/layout_fused_{placement,refusals}.rs`, `crates/application/tests/layout_fused_operation.rs`. 다음: S4(spiro·central reduction).

## P43 S2: 고리 peel 계획 (T4)

`crates/domain/src/layout/ring_peel.rs`(자식 priority·relations·centre·peel)가 S1 시스템마다 계획을 낸다. 작업 집합은 시스템의 기저 고리뿐이고(대체·파생 고리는 후보가 아니다), 거절 순서는 Bridged(고리 쌍이 결합 둘 이상 공유) → LargeRing(12원 초과) → NotRegular(S1 표시) → peel. regular 우선순위는 i32(입력 u16으로 증명), bridge 우선순위는 i64로 계산해 i32로 좁히며 넘치면 오류. 동률은 앞선 고리 id. S2의 모든 단계는 Regular다(브리지 peel은 P44). central reduction 후보(원소 번호 >10, 시스템 결합이 모두 단일 공유 결합, 둘 이상)를 표시만 한다. 모듈이 pub이라 `allow(dead_code)`는 필요 없어 S1 것까지 지웠다(clippy 확인). S3에 넘길 것: 단일 고리 시스템의 삼중 결합 끝(cyclooctyne)은 P42가 이미 그리므로 NotRegular를 적용하지 말 것, cubane·propellane 같은 비평면 코어는 S1 표시로는 regular라 S3에서 거절할 것, 요청 경로에 올리기 전에 중단 지점을 넣을 것(O(k³)). 시험: `crates/domain/tests/layout_ring_peel.rs`와 priority·relations 모듈 단위 시험. 다음: S3(융합 미리보기).

## P43 S1: 고리 카탈로그·시스템 (T4)

T4 시작. 결정은 roadmap P43 note에 있다(REA `spec/phase7-ring-*`·`phase7-layout-ring-*-contract.md`를 행동 설명으로만 읽음). `crates/domain/src/layout/ring_catalog.rs`(자식 bits·classifier·prepare·sort·low_rank·topology·derived·high_rank·assemble)가 성분별 rank r=E−V+1로 r≤9는 기본 기저와 부분집합 정련(비교 10만 번 한도, 넘으면 현재 기저 유지·Tripped 보고), r>9는 경로 전선 생성기(경로 10만 한도, 넘으면 search_limit)로 카탈로그를 만들고, 프로필 0(기저)·1(초기)·4(파생 깊이 3, 후보 10만 한도)를 준다. `layout/ring_system.rs`는 공유 결합 시스템, 다른 시스템 사이 spiro 접합, 정다각형 호환(다중 결합 공유·삼중 결합 끝·고리 안 TRANS 이중 결합) 표시를 준다. 공개 계약·모델은 그대로. 남긴 것: 높은 rank 생성기의 일부 동률 처리와 introsort 순열은 REA 사례와 직접 대조하지 않았다(불변식만 검사), 같은 시스템 안 원자 접촉은 기록하지 않는다(REA는 기록). 시험: `crates/domain/tests/layout_ring_catalog.rs`, `layout_ring_systems.rs`. 다음: S2(peel 계획).

## P37 마감

P37(기하 객체·3D 좌표·측정 주석)을 문서화한 한계와 함께 `done`으로 닫았다(2026-12-14). #335–#345로 납품했고 마지막 병합은 `9563fdbc`이며 main CI run 49208116937이 성공했다. 추적은 MODEL-01.geometry-references, MODEL-04.geometry-3d, RENDER-01.geometry-marks, LAYOUT-03.orbital-placement를 implemented로 더하고 네 요구사항의 rest에서 P37을 뺐다(요구사항 상태 집계는 그대로, 부분 129개). 3D 구조 생성 엔진은 없고, 한계와 근거는 `docs/verification/p37-completion.md`에 있다. T3(편집기 출력: P38, P39, P40, P36, P37)이 완료됐으며 다음은 T4(배치 전체: P43–P47, 사용자 요청이 있을 때)이고, MCP D4 대체 경로는 남은 트랙을 모두 마친 뒤에 한다.

## P37 S4b: 웹 Place orbital 카드

`editor/orbital-place.ts`(선택 순서 역할 판정, 누를 때 스냅샷, `place_orbital` 하나)와 `components/orbital-place-card.tsx`를 기하·측정 카드 옆에 붙였다. `AddActionGroup`에 선택 prop `unavailableLabel`을 더해 목록 이름을 "Unavailable orbital placement"로 했다. 종류·채움 기본값은 오비탈 도구의 현재 선택을 마운트 때 복사한다. 웹 corpus의 place_orbital reject 덮어쓰기는 지웠다. 남긴 것: 카드는 원자를 활성 배치로 제한한다(서비스는 여러 배치 허용), 편집 뒤 선택 순서가 문서 순서로 바뀌는 기존 동작. 시험: `scripts/web-orbital-place-client-check.mjs`, `test:browser:orbital-place`. 다음: S5(P37 마감).

## P37 S4a: 오비탈 배치 명령

`place_orbital`은 원자나 centroid·point_at 객체의 2D 위치에, 선택적으로 점이나 선 방향(+`offset_deg`)으로 각도를 정해 보통 오비탈을 한 번 추가한다(연결 저장 없음). 계산은 `crates/domain/src/document/geometry/placement.rs`가 S2a1 평가를 그대로 써서 트랜잭션 안에서 한다. 새 이유 코드 `orbital_placement_invalid`·`orbital_placement_unavailable`(SceneError 45개). 명령 68개·트랜잭션 행 79개. 남긴 것: point_at_distance의 2D 값은 S2a1대로 3D 비율을 쓸 수 있다(CONTRACT에 적음), 상태 코드는 메시지에만 있다, 웹 corpus는 S4b까지 place_orbital을 reject로 덮어 둔다(S4b에서 지운다). 다음: S4b(웹 Place orbital 카드: 종류·채움·오프셋 ±90, 선택 순서), S5(마감).

## P37 S3c: 웹 측정 도구

S2b 기하 도구를 그대로 따라 인스펙터에 Measurement 카드(`measurement-creation.ts`, Add distance·angle·dihedral, 선택 순서, 역할 정렬: 점 먼저·선 먼저·가운데 점이 꼭짓점)와 측정 폼(라벨 오프셋 dx·dy pt, 색, `update_measurement`, 2D/3D 값)을 붙였다. 검사 일정은 `useGeometryInspectionOutcome`로 나눠 함께 쓴다. 캔버스는 연결선과 라벨 상자를 맞힘 대상으로 쓰고(형제 hit 그룹, S3b 잉크 그룹은 그대로), 측정은 움직이지 않는다. 남긴 것: 편집 뒤 선택이 문서 순서로 다시 잡혀 클릭 순서가 사라지는 기존 동작, JS `toFixed`와 Rust 반올림이 정확한 이진 동점에서 끝자리가 다를 수 있음. 기하 행도 계약대로 `Checking…`로 맞췄고, 추가 버튼 그룹(`add-action-group.tsx`), 검사 보기(`inspectionView`), 편집 확인(`object-edit.ts`)은 기하와 측정이 함께 쓴다. 시험: `scripts/web-measurement-edit-client-check.mjs`(140), `test:browser:measurement-edit`. 다음: S4.

## P37 S3b: 측정 그리기

바탕 2D 점을 잇는 0.8 pt 점선(3 2)과 값 라벨(3D ok면 3D, 아니면 2D 값에 " (2D)", 둘 다 없으면 "n/a"; Å은 소수 2자리, 각은 1자리)을 `svg/measurement_marks.rs`가 배치한다. 라벨 상자는 캡션 예약(`caption::centred_reservation`)을 쓰되, 공유 글자 폭 표에 없는 `.`·공백·`-`·괄호·`°`·`Å`·`/`는 측정 전용 상한(번들 글꼴 실측 이상)을 쓴다(1.1 em 대체 폭이면 라벨이 1.6배 넓어 페이지 경계를 넘었다). 모델 `chemifree-svg-13`/`chemifree-scene-12`. 웹은 그리기만 한다(`scene-measurement.tsx`, 기준선 0.3 em 상수는 Rust 골든으로 검사). 남긴 것: 측정만 있는 그림의 배치 실패 문구가 여전히 "Graphics and images"라고 한다. 시험: `crates/application/tests/measurement_draw.rs`(골든 `fixtures/svg/measurement-marks-*`), `scripts/web-measurement-client-check.mjs`, `test:browser:measurement-draw`. 다음: S3c(웹 도구).

## P37 S3a: 측정 모델

사용자 결정(2026-12-13): 3D 좌표 없는 이면각은 거절, 라벨은 3D 우선·없으면 2D에 "(2D)"(S3b). 장면 종류 `measurement`(distance [P,P]/[P,line]/[P,plane], angle [P,V,P]/선·평면 쌍, dihedral [P,P,P,P]), 명령 `add_measurement`·`update_measurement`, 거절 `measurement_invalid`·`geometry_needs_3d`·`geometry_mixed_instances`, 삭제 `reference_in_use`. 값은 `document.geometry_inspect`의 `measurements`(모델 `chemifree-geometry-2`), 2D 거리는 pt×1.523/결합 길이, 이면각은 IUPAC 부호. 네이티브 v40(`label_offset` 필수). 계산은 `crates/domain/src/document/geometry/measurement.rs`·`evaluate/`. 아직 그리지 않는다. 남긴 것: checks.rs의 몇몇 오래된 버전 범위 문구(label_weight 등, 이번 변경과 무관). 시험: `crates/application/tests/measurement_*.rs`, `crates/providers/tests/measurement_format.rs`. 다음: S3b(라벨·연결선 그리기), S3c(웹).

## P37 S2b: 웹 기하 도구

웹만 바뀌었다. Inspector의 Geometry 카드(`geometry-add-card.tsx`, 논리 `editor/geometry-creation.ts`)가 선택 순서대로 바탕을 잡아 `add_geometry` 하나를 보낸다(REA처럼 선택에서 추가). 맞지 않는 버튼은 꺼지고 이유를 목록으로 보인다. 기하 하나를 고르면 `geometry-form.tsx`가 색·값을 `update_geometry`(바뀐 키만, restart-refused)로 고치고 `document.geometry_inspect` 결과를 보인다(`use-geometry-inspection.ts`). 캔버스는 표시를 클릭·marquee로 고르고 fit에 넣으며, 정렬·변환은 기하 루트를 건너뛴다. 끌기 중 표시는 편집이 끝날 때까지 그대로다. 시험: `scripts/web-geometry-edit-client-check.mjs`, `test:browser:geometry-edit`. 다음: S3(측정).

## P37 S2a2: 기하 객체 그리기

점·centroid는 별표(8 pt 세 획), 선은 맞춘 방향의 선분(양끝 +10%), 평면은 바탕 원자 2D 중심의 12×8 pt 평행사변형, 법선은 점 위치의 ⊥ 표시(0.8 pt, 객체 색). 점·선은 2D 상태 ok일 때만, 평면·법선은 3D 상태와 상관없이 그린다. `svg/geometry_marks.rs`, 모델 `chemifree-svg-12`/`chemifree-scene-11`. 그린 기하 객체만 페이지 단위이고 그리지 않은 객체는 off_grid·`pdf_off_grid`를 만들지 않는다. 웹은 render.scene 표시를 그리기만 한다(`scene-geometry-marks.tsx`). S2b로 남긴 것: 캔버스 선택·fit box·원자 끌기 미리보기에서 표시가 따라가기, 도구와 폼, 기하 루트를 빈 단위로 보는 정렬 판정. 시험: `crates/application/tests/geometry_draw.rs`(골든 `fixtures/svg/geometry-marks*`), `scripts/web-geometry-client-check.mjs`, `test:browser:geometry-draw`. 다음: S2b(웹).

## P37 S2a1: 기하 객체 모델

사용자 결정(2026-12-13): 장면 종류 `geometry` 하나, 2D·3D 둘 다 평가, 평면·법선은 2D에서 작은 표시(그리기는 S2a2), 바탕 원자의 xyz를 지우면 상태만 바뀜, 장면 클립보드는 거절. REA에서 종류, 법선=[점, 평면], 1.523 Å/결합 길이를 따랐다. 명령 `add_geometry`·`update_geometry`, 거절 `geometry_invalid`·`geometry_needs_3d`·`geometry_mixed_instances`, 삭제는 `reference_in_use`, 조회 `document.geometry_inspect`(MCP 도구 아님), 네이티브 v39. 계산은 `crates/domain/src/document/geometry*`·`scene/geometry*`. 그리지 않으므로 SVG·PNG·PDF·`render.scene` 모델은 그대로다. 남긴 것: history 복원에서 geometry 종류·basis가 바뀐 change를 거절하는 검사(이미지 asset 검사와 비슷)는 넣지 않았다; 웹은 geometry 루트를 빈 단위로 보아 섞인 선택의 정렬을 막는다(S2b에서 결정). 시험: `crates/application/tests/geometry_*.rs`. 다음: S2a2(그리기), S2b(웹).

## P37 S1c: 웹 3D 좌표

웹만 바뀌었다. reader가 `atoms[]`와 instance 위치의 `xyz`를 검증하고(유한, ±10000, null 거절, 첫 배치와 일치), 원자 검사기에 `3D coordinates: all N atoms / K of N atoms / none` 줄을, 원자 하나를 골랐을 때 `coordinates-3d-panel.tsx`의 X·Y·Z(Å) 폼과 Apply·Clear를 둔다. 순수 논리는 `editor/coordinates-3d-edit.ts`. 시험: `scripts/web-coordinates-3d-client-check.mjs`, 브라우저 `scripts/web-coordinates-3d-check.mjs`(`test:browser:coordinates-3d`, CI 단계). 다음: P37 S2(기하 객체: 점·선·평면·centroid·normal).

## P37 S1b: CDXML·CDX 3D 좌표

조언자 둘이 단위(20 pt = 1 Å)와 규칙에 일치했고, 축 방향은 사용자 규칙대로 REA 분석(ChemDraw가 모델 XYZ를 내보낼 때 Y·Z 부호를 바꿈)을 따랐다. 실제 노드 3D 샘플은 없어서 방향은 미확인으로 CONTRACT에 적었다. 노드의 `Position3D`(CDXML `xyz`, CDX 0x0201 z·y·x)를 형식화했고, 다른 객체의 `xyz`는 그대로 opaque다. 가져오기는 있는 원자만 저장하고 일부만이면 정보성 `coordinates_3d_partial`, 범위 밖은 `coordinates_3d_invalid`. 내보내기는 2D와 3D를 함께 써서 CDXML·CDX의 `coordinates_3d_not_written`이 없어졌다. CDX는 ±1638.4 Å 밖을 거절하고 반올림은 기존 precision 손실. 시험: `crates/application/tests/coordinates_3d_cdxml_cdx.rs`(돌연변이 9개 확인)와 provider 시험. 다음: S1c(웹: 3D 상태 줄과 원자 하나의 x·y·z 편집).

## P37 S1a: 저장된 3D 원자 좌표

P37 계획(2026-12-12): 조언자 둘이 일치한 부분은 그대로, 다른 부분은 사용자 결정으로 정했다(3D 좌표 먼저, 2D 변환은 xyz를 바꾸지 않음, 2D만 있는 원자의 평면·법선 거절, 오비탈은 한 번 배치). S1a는 웹 없이 Rust만: 배치된 원자마다 선택적 `xyz`(Å, 유한, ±10000), 명령 `set_atom_coordinates_3d`(null은 지움, 잘못된 값·중복은 `invalid_command`/`coordinates_3d_invalid`), 네이티브 v38(위치의 `xyz`, history의 `coordinates_3d`), 그래프 클립보드 v2(xyz가 있을 때만), 문서 보기의 `xyz`(있을 때만). MOL/SDF V2000·V3000은 `3D` 코드나 0이 아닌 z면 xyz를 보존하고, 모든 원자에 xyz가 있으면 3D 기록과 `coordinates_2d_not_written`, 일부만이면 2D와 `coordinates_3d_partial`을 낸다. SMILES·CDXML·CDX는 `coordinates_3d_not_written`. 자기 3D 내보내기를 다시 읽을 때 `source_header` 손실이 나지 않게 했다. 시험: `crates/application/tests/coordinates_3d*.rs`와 provider 형식 시험. 다음: S1b(CDXML·CDX 3D), S1c(웹).

## P36 마감

P36(그래픽·이미지·레이어)을 문서화한 한계와 함께 `done`으로 닫았다(2026-12-12). 납품은 앞선 P36a–k(#204, #206–#208, #210–#216; 후속 #209·#217·#219)와 T3 마감 슬라이스 #322(S1a 화살표 머리·variant), #323(S1b), #324(S2a 스타일), #325(S2b), #326(S3a 기호), #327(S3b), #328(S4a 오비탈), #329(S4b), #331(S5a 이미지 crop), #332(S5b), #333(S6 순서 이름·이미지 수명)이다. #330(CI timeout)은 P36 슬라이스가 아니다. 마지막 코드 납품은 #333(병합 `bf13de03`)이고 main CI run 48968436951이 성공했다. 근거와 한계는 `docs/verification/p36-completion.md`에 있다: 회전은 이미지 90° 단위 회전·뒤집기와 장면 변환, clip은 이미지 crop만, 그룹·레이어는 기존 그룹과 같은 부모 안 z-order이고, 이미지 수명(저장·다시 열기·draft 복구·Undo/Redo·내보내기·삭제 Undo)은 `crates/application/tests/image_lifecycle.rs`가 검사한다. 이 마감 기록이 "다른 이름으로 저장이 이미지를 보존한다는 시험이 없다"는 빈틈을 `a_save_as_copy_holds_the_oriented_cropped_image_in_its_place` 하나로 메웠다. 화살표는 반응 역할이 없고 위치로 추론하지 않는다. 하지 않은 것: 개체·그룹 clip, 이름 있는/잠금/숨김 레이어, 순서 단축키, 다중·부모 간 순서, 쌍극자·no-go 화살표, query 기호, 생체 도형, 호·다중 구간 도형·그라디언트, 이미지 클립보드, PNG 외 이미지(이미지 교체는 삭제 뒤 추가). 추적: MODEL-04.scene-graphics, RENDER-01.scene-graphics를 implemented로 더하고(MODEL-04는 partial이 됨) MODEL-01·MODEL-04·RENDER-01·STYLE-01의 rest에서 P36을 뺐다. 아래 "P36 현재 기준" 이하의 P36 `in_progress` 서술은 당시 기록이다. 다음: P37(T3 순서).

## P36 S6: 장면 순서 이름과 이미지 수명 검사

사용자 결정(2026-12-10)으로 장면 순서 버튼 네 개를 ChemDraw 이름으로 바꿨다: Earlier→Send Backward, Later→Bring Forward, First→Send to Back, Last→Bring to Front. 동작·명령은 그대로이고 단축키는 넣지 않았다. 시험: `crates/application/tests/image_lifecycle.rs`(회전·crop·그룹·순서·그룹 해제 연쇄, 전체 Undo/Redo, 저장·다시 열기, SVG·PDF·PNG 내보내기, crash 뒤 draft 복구, 순서 변경 뒤 삭제 Undo), `web-image-check.mjs` 작업공간 단계(Crop 폼, Bring Forward/Send Backward, Undo/Redo, 저장 뒤 새로 고침). 버튼을 이름으로 찾던 `web-scene-order-check`·`web-ellipse-check`도 새 이름을 쓴다. 다음: S7(P36 마감 기록).

## P36 S5b: 웹 crop 폼

웹만 바뀌었다. 이미지 하나를 고르면 이미지 패널의 geometry 폼 아래에 `image-crop-form.tsx`(`Crop of {id}`: 원본 PNG 기준 Left·Top·Right·Bottom 정수 픽셀, `Original size W × H px; kept size w × h px.`, Apply crop, Remove crop)가 나온다. 순수 논리는 `editor/image-crop-edit.ts`(insetsOf, cropFromInsets, imageCropCommands; 0 네 개는 null, 바뀌지 않으면 보내지 않음). 시험: `scripts/web-image-crop-client-check.mjs`, 브라우저 `scripts/web-image-crop-check.mjs`(`test:browser:image-crop`, CI 단계, 2×2 PNG의 왼쪽 빨강 열로 그려진 영역 확인). CONTRACT의 미지원 목록과 명령 표도 crop에 맞췄다. 다음: S6(Forward/Backward와 이미지 수명 시험).

## P36 S5a: 이미지 crop

조언자 둘이 일치했고(REA에는 그림 crop 동작이 없어 Chemifree 정책), 줄어든 상자는 서버가 계산하고 숨은 픽셀은 내보낼 때 알린다는 것은 사용자가 골랐다. 이미지에 `crop`(null 또는 원본 PNG 정수 픽셀 `{x,y,width,height}`, 방향 적용 전, 전체면 null) 추가. `set_image_crop {object, crop}`은 축별 배율을 유지하고 보이는 픽셀을 제자리에 두도록 상자를 다시 계산한다(홀수 회전은 축 교환, null은 전체 복원). 잘못된 값은 `image_crop_invalid`. `update_image_geometry`와 변환은 crop을 바꾸지 않는다. 그리기는 재인코딩 없이 중첩 `<svg viewBox>`로 자르고 PNG·PDF는 SVG를 따른다(`chemifree-svg-11`, `chemifree-scene-10`, crop 없는 이미지는 바이트 동일). SVG·PDF 내보내기는 crop된 이미지가 있으면 `image_crop_hidden_pixels`(Retained, 동의 불필요)를 알리고 PNG는 알리지 않는다. 네이티브 v37(v1–36은 키 금지·null로 읽음, v38 거절, crop 하나 64바이트). 시험: `crates/application/tests/image_crop.rs`, `crates/providers/tests/image_crop_format.rs`, `scripts/web-image-crop-client-check.mjs`(골든 `image-crops-layout.json`·`image-crops.svg`와 웹 그리기 대조), 기존 고정값 갱신, render_scene의 null 허용 목록에 `/crop`. 다음: S5b(웹 crop 폼).

## CI check 제한 시간 40분

#329와 그 병합 뒤 main의 `check` 작업이 25분 제한에 걸려 conformance 단계에서 취소됐다(테스트 3310개는 모두 통과). 코드 변화가 아니라 느린 runner 때문이다(차가운 빌드 6m33s→8m38s, nextest 402s→635s). `.github/workflows/ci.yml`의 `check` 제한을 40분으로 올렸다. #329는 `check`가 끝나기 전에 병합됐으므로, 이 PR의 CI와 병합 뒤 main CI가 #329를 포함한 main의 첫 완전한 `check`다.

## P36 S4b: 웹 오비탈 도구와 폼

웹만 바뀌었다. S3b 기호 도구를 그대로 따라 툴바에 Orbital 도구(단축키 O)와 종류·채움 ToggleGroup(`orbital-tool-controls.tsx`, 기본 p·Open, Shaded를 못 쓰는 종류로 바꾸면 Filled로)을 더했다. 끌지 않은 클릭은 `add_orbital` 하나(dxy만 `angle_deg` 45), 누를 때 문서·revision·서비스 세대·도구·종류·채움을 잡고 바뀌면 보내지 않으며 새 오비탈은 선택하지 않는다. 오비탈 하나를 고르면 `orbital-form.tsx`(Size 4–200, Angle ±90, Fill, Color, Apply, Use default)가 나온다. 순수 논리는 `editor/orbital-creation.ts`·`editor/orbital-edit.ts`. 시험: `scripts/web-orbital-client-check.mjs`, 브라우저 `scripts/web-orbital-check.mjs`(`test:browser:orbital`, CI 단계). 남은 접근성 메모: sp±·dz²± 버튼의 접근 이름(Hybrid plus 등)이 보이는 글자를 포함하지 않는다(WCAG 2.5.3). 다음: S5(이미지 crop).

## P36 S4a: 오비탈

MCP: 오비탈 명령 둘로 `tools/list`가 66,736바이트가 되어 64 KiB 경보를 넘었다. 사용자는 대부분 쓰지 않는 명령 형식을 도구 목록에 모두 넣는 것이 좋지 않다고 보고 D4 대체 경로(op만 요구하는 열린 `commands`와 요청한 명령의 형식만 돌려주는 읽기 전용 도구)를 **남은 트랙을 모두 마친 뒤** 만들기로 했다. 그때까지 경보선은 임시 128 KiB(`apps/mcp/tests/transaction_commands_schema.rs`, 기록 `docs/verification/p82-s4-command-schema.md`). 조언자 둘이 일치했고, 종류는 REA 목록(행동 설명만)을 따랐으며, 크기 하나(로브 길이)와 선택·정렬 기준(중심점)은 사용자가 골랐다. 새 scene 객체 `orbital`(`orbital` 종류 s·oval·lobe·p·hybrid_plus·hybrid_minus·dz2_plus·dz2_minus·dxy, 핵 `position`, `size` L 4–200 pt, `angle_deg`, `fill` open·filled·shaded, `color`)은 기호처럼 원자에 붙지 않고 종류가 불변이며 화학 의미가 없다(codec은 `scene_object` 손실). `add_orbital`(기본 20·0·open·null), `update_orbital`(네 값 통째), 잘못된 값은 `orbital_invalid`, shaded는 s·oval·lobe·p만. 기하: 위쪽 로브 `M 0 0 C −0.55l −0.3l −0.4l −l 0 −l C 0.4l −l 0.55l −0.3l 0 0 Z`를 돌려 쓰고, s 원 L/2, oval L/3×L/2, hybrid 작은 로브 0.35L, dz2 고리 0.45L×0.15L, dxy 네 로브. filled 부분은 종류별(p 위, hybrid_plus 큰 쪽, hybrid_minus 작은 쪽, dz2_plus 로브, dz2_minus 고리, dxy 위아래), shaded는 색을 흰색 위 30%(정수 반올림, null은 #B3B3B3), 웹은 테마 배경 위 30%. 선 1.0 pt 고정. 배치는 Rust `svg/orbital.rs`, render.scene `path` 표시(M·C·Z, 0.01 반올림, SVG와 같은 문자열), `chemifree-svg-10`·`chemifree-scene-9`. 네이티브 v36(v1–35 금지, v37 거절, 오비탈 하나 256바이트), clipboard v10(오비탈이 있을 때만), `transform_plan`의 `orbitals`. 시험: `crates/application/tests/orbital.rs`, provider 형식 시험, `scripts/web-orbital-client-check.mjs`(웹 reach 고정 포함), 기존 고정값 갱신. 다음: S4b(웹 오비탈 도구·폼, dxy 기본 각도 45).

## P36 S3b: 웹 기호 도구와 폼

웹만 바뀌었고 계약·저장 형식은 같다. 툴바에 Symbol 도구(단축키 S)와 종류 선택(ToggleGroup, `symbol-tool-controls.tsx`, 기본 plus)을 더했다. 캔버스에서 끌지 않고 누르면 그 점에 `add_symbol` 하나를 보낸다(`editor.createSymbol`, 그래픽 생성처럼 누를 때 문서·revision·서비스 세대·도구·종류를 잡고 바뀌면 보내지 않으며, 새 기호는 선택하지 않는다). 기호 하나를 고르면 Scene 패널에 `symbol-form.tsx`(종류 읽기 전용, Angle 텍스트, Color, Apply, Use default, +90/−90)가 나온다. 순수 논리는 `editor/symbol-creation.ts`·`editor/symbol-edit.ts`(정규화 후 같으면 보내지 않음). 시험: `scripts/web-symbol-client-check.mjs`(편집 명령과 웹 reach 5.5 pt를 계약 기하표에 고정), 브라우저 `scripts/web-symbol-check.mjs`(`test:browser:symbol`, CI 단계). 다음: S4 오비탈.

## P36 S3a: 과학 기호

조언자 둘이 일치했고 선 굵기 고정과 종류 불변은 사용자가 골랐다. 기호 종류는 REA 분석(전하·원 안 전하·전자·dagger)을 따르고 모양은 독자 설계다. 새 scene 객체 `symbol`(`symbol` 종류 plus·minus·circled_plus·circled_minus·radical·lone_pair·dagger, 중심 `position`, `angle_deg` [0,360), `color` 대문자 #RRGGBB 또는 null)은 원자에 붙지 않는다(그룹이나 의미 없는 reference로 묶음). `add_symbol`은 추가, `update_symbol`은 각도·색을 통째로 바꾸고, 종류는 못 바꾼다. 잘못된 각도·색은 `symbol_invalid`. 이동·정렬·삭제·그룹·순서·clipboard는 그대로 되고, `transform_selection` 회전은 각도에 더하며 반사는 a→180−a(가로축)·a→−a(세로축)다. 선택 범위는 `objects`, 마퀴·정렬은 중심점, 페이지 소속과 view box는 잉크. 기하는 고정 pt(plus·minus 팔 3, 선 1.0; 원 안 전하 반지름 4.5, 선 0.8, 안쪽 팔 2.5; 라디칼 점 반지름 1.4는 원자 라벨 점과 같음; 고립 전자쌍 ±2.4; dagger 줄기 ±5, 가로대 y −2 폭 ±2.5). 화학·layout·codec은 기호를 읽지 않는다(CDXML·CDX·MOL·SDF·SMILES는 `scene_object` 손실). 배치는 Rust `svg/symbol.rs`(`chemifree-svg-9`·`chemifree-scene-8`), render.scene은 line·circle·dot 표시를 싣고 웹이 그린다(hit 6 pt + 5 px). 네이티브 v35(v1–34 금지, v36 거절, 기호 하나 224바이트), scene clipboard v9(기호가 있을 때만), `document.transform_plan`에 `symbols` 배열 추가. 시험: `crates/application/tests/symbol.rs`, `crates/providers/tests/symbol_format.rs`, `scripts/web-symbol-client-check.mjs`, 기존 고정값 갱신. 다음: S3b(웹 기호 도구·폼).

## P36 S2b: 웹 스타일 조절

graphic 패널에 graphic 하나가 선택되면 Graphic style 폼이 나온다(`apps/web/src/components/graphic-style-form.tsx`, 명령 작성은 `apps/web/src/editor/graphic-style.ts`). 캡션 색 입력과 같은 방식으로 Stroke color 텍스트(빈칸은 테마 전경색), Dash select, 사각형·타원·다각형에만 Fill color 텍스트(빈칸은 채움 없음)가 있다. 대문자 `#RRGGBB`가 아니면 칸이 invalid가 되고 아무것도 보내지 않는다. Apply style은 스타일 전체를 `set_graphic_style`로 보내고 모두 기본값이면 null을 보내며, 저장값이 바뀌지 않으면 꺼진다. Use default style은 null을 보낸다. 누를 때의 문서·revision·그래픽을 지켜 앞선 revision 뒤 대기 편집은 취소되고, 재시작된 서비스에는 재생하지 않는다. 화살표 폼의 select는 공용 `choice-select.tsx`로 옮겼다. 계약·모델 변화 없음. 시험: `scripts/web-graphic-style-client-check.mjs`에 명령 작성 시험, 새 브라우저 시험 `npm run test:browser:graphic-style`(CI 단계 추가)이 엄격한 색 입력, 선 색·점선, 화살표 머리 색·실선, 사각형 채움, undo/redo, 기본 스타일, 대기 편집 취소, v34 저장·재열기를 본다. 다음: S3(과학 기호).

## P36 S2a: 그래픽 스타일(색·점선·채움)

조언자 둘이 일치했고 점선 길이만 사용자가 골랐다(선 굵기 비례). `set_graphic_style`은 graphic 하나의 `style`(`{color, dash, fill}` 또는 null)을 통째로 바꾼다. color·fill은 null이거나 대문자 `#RRGGBB`(캡션 색 규칙), dash는 solid·dashed·dotted, 채움은 사각형·타원·다각형만이고 어기면 `graphic_style_invalid`, 키 누락·모르는 dash는 `invalid_request`다. 모두 기본값인 style은 null로 저장한다(저장 파일·붙여넣기에는 기본값 객체가 올 수 없다). null은 예전 그림과 같고(웹 전경색, 내보내기 검정), 명시 색은 선과 화살표 머리에 칠하며 머리는 항상 실선이다. dashed는 3w 2w(butt 끝), dotted는 0 2w(둥근 끝), w는 실제 선 굵기, 길이는 최소 0.5 pt. 선택·hit는 바뀌지 않는다. 배치는 Rust `svg/scene.rs`·`svg/writer.rs`(`chemifree-svg-8`·`chemifree-scene-7`), 웹은 render.scene에서 색·점선·채움을 그리고 null 색은 테마 토큰을 쓴다. 네이티브 v34(v1–33 키 금지, v35 거절, style 하나 64바이트), scene clipboard v8(style이 있을 때만, arrow 키도 필수). CDXML·CDX는 계속 `scene_object` 손실. 시험: `crates/application/tests/graphic_style.rs`, `crates/providers/tests/graphic_style_format.rs`, `scripts/web-graphic-style-client-check.mjs`, 기존 고정값(버전·모델 id·카탈로그 수·parity fixture의 null style 키) 갱신. 다음: S2b(웹 스타일 조절).

## P36 S1b: 웹 화살표 조절

graphic 패널에 화살표·spline 하나가 선택되면 Arrow appearance 폼이 나온다(`apps/web/src/components/graphic-arrow-form.tsx`, 명령 작성은 `apps/web/src/editor/graphic-arrow.ts`). Start head·End head select와 화살표에만 Variant select가 있고, 그래픽이 실제로 그리는 모양(null이면 화살표는 끝에 full 머리, spline은 머리 없음)에서 시작한다. single이 아닌 variant를 고르면 양 끝이 none이 되고 머리 select가 꺼진다. Apply arrow는 명시 화살표 하나를 `set_graphic_arrow`로 보내고(기본 모양과 같아도 보냄), Use default appearance는 null을 보낸다. 누를 때의 문서·revision·그래픽을 지켜서 앞선 revision 뒤 대기 편집은 취소되고, 재시작된 서비스에는 재생하지 않는다. 계약·모델 변화 없음. 시험: `scripts/web-graphic-arrow-client-check.mjs`에 명령 작성 시험을 더했고, 새 브라우저 시험 `npm run test:browser:graphic-arrow`(CI 단계 추가)가 폼 표시 조건, 머리·variant 적용과 그림, undo/redo, 기본 모양, spline, 대기 편집 취소, v33 저장·재열기를 본다. 다음: S2(색·점선·채움, v34, clipboard v8).

## P36 S1a: 화살표 머리와 variant

P36 마감 계획(2026-12-09, 조언자 일치·사용자 결정)은 로드맵 P36 note에 있다: clip은 이미지 crop만, 레이어는 기존 z-order, 화살표는 반응 역할 없음, 스타일은 색·점선·채움, 과학 기호는 REA 분석(전하·원 안 전하·라디칼/전자쌍·dagger, 오비탈 s·p·dxy·dz2·hybrid 독자 설계)을 따른다. S1a는 사용자 결정(끝마다 머리 + 직선 variant)대로 `set_graphic_arrow`와 graphic `arrow` 필드(`{start, end, variant}` 또는 null)를 넣었다. 머리는 none·full·half_left·half_right·open, variant는 single·equilibrium·retrosynthetic·resonance다. spline은 single만, variant가 single이 아니면 양 끝은 none이고, 어기면 `graphic_arrow_invalid`, 화살표·spline이 아닌 graphic은 `graphic_command_mismatch`다. null은 예전 그림과 바이트가 같다. 배치는 Rust `svg/scene.rs`(새 `open_head` 표시, `chemifree-svg-7`·`chemifree-scene-6`)이고 웹은 render.scene을 그리며 미리보기 기하가 같다. 네이티브 v33(v1–32는 키 금지, v34 거절), scene clipboard v7(화살표가 있을 때만; 붙여 넣은 잘못된 화살표는 `clipboard_scene_fragment_invalid`). 화살표는 화학·반응·codec이 읽지 않는다. 시험: `crates/application/tests/graphic_arrow.rs` 외 domain·provider·clipboard·svg 시험, 웹 client check, parity fixture는 null arrow 키 9개만 더했다. 다음: S1b(웹 화살표 조절).

## P40 마감 기록

P40(다중 페이지·페이지 배치·PDF/인쇄)을 문서화한 한계와 함께 `done`으로 닫았다(2026-12-09). 납품은 #315(S1 모델·v32), #316(S2 페이지 연산·render.scene pages), #317(S3 웹 Page setup 카드), #318(S4a PDF), #319(S4b 웹 PDF·Print), #320(S5 region 내보내기)이고, 마지막 코드 납품은 #320(병합 `4a713534`, main CI 48114699006 성공)이다. 근거와 한계는 `docs/verification/p40-completion.md`에 있다: 화면·내보내기·인쇄가 같은 칸 계산(`svg/pages.rs`)과 pt 단위를 쓰고, 경계를 넘는 단위는 이동·복제에서 거절하며 내보내기에서는 동의 필요 손실로 알린다. 하지 않은 것: 페이지 객체·쪽별 설정·머리글/쪽 번호, OS 인쇄, 태그 PDF, 자유 crop. 추적: MODEL-01.page-setup, RENDER-01.pdf-export, RENDER-02.region, STYLE-01.page-setup을 implemented로 더하고 각 rest에서 P40을 뺐다. 다음: T3 순서대로 P36.

## P40 S5: region 내보내기

사용자 결정(2026-12-08, 나머지는 조언자 일치). SVG·PNG·PDF 내보내기가 선택적 `region`을 받는다: `{kind:"drawing"}`(생략과 같고 바이트가 같다), `{kind:"page", index}`(0부터 세는 행 우선 칸), `{kind:"selection", selection}`(`document.selection_scope` 모양의 명시 선택, 저장된 선택은 쓰지 않음). 페이지 region은 칸 사각형, 선택 region은 선택이 닿은 S2 단위 **전체**의 잉크 합집합이다(원자는 그것을 그리는 모든 배치에서 연결 성분 단위를, group 안이면 바깥 group을 고른다). region은 SVG viewBox·PNG view box·PDF 한 쪽(쪽 index는 칸 번호, 선택은 0)이 되고 마크업은 바뀌지 않는다. 거절은 `page_setup_missing`·`page_index_out_of_range`·`selection_unknown`·새 `region_empty`. 페이지·선택 region에서는 `page_setup`·`pdf_page_crossing`·`pdf_off_grid` 손실을 빼고 동의 필요 손실 `region_crossing`(페이지는 인쇄 영역 기준)을 더한다. 응답은 `result.region`을 돌려준다. 코드: `crates/application/src/svg/region.rs`, `operations/region.rs`, MCP `region` 인자. 웹: Export 카드의 Region select(Whole drawing·Page N·Selection, 선택이 비면 비활성), 영역을 바꾸면 흐름을 다시 만들고, 선택은 미리보기 때 고정되며, Print (PDF)는 카드의 영역을 따르고, 고른 페이지가 사라지면 Whole drawing으로 돌아간다(`lib/export-region.ts`). 리뷰에서 나온 두 가지를 고쳤다: 웹 PDF 읽기가 region PDF를 칸 번호(선택은 0)를 단 한 쪽으로만 받도록 했고, MCP 내보내기에 `region`을 더했다. 한계: raster 글꼴 손실은 전체 그림의 글자로 계산한다(보수적). 시험: `crates/application/tests/export_region.rs`, conformance `export-region.json`, `web-export-region-client-check.mjs`(test:client), 브라우저 `web-export-region-check.mjs`(`test:browser:export-region`, CI 단계, 32사례). 다음: S6 P40 마감 기록.

## P40 S4b: 웹 PDF 내려받기와 Print (PDF)

조언자 일치(2026-12-08). Export 카드에 **PDF document**(`apps/web/src/components/pdf-export-panel.tsx`, 도우미 `lib/pdf-export.ts`, 클라이언트 `exportPdf`)를 PNG picture 다음에 넣었다. 응답 읽기는 엄격하다(`chemifree-pdf-1`, `%PDF-`로 시작, 0부터 세는 양수 크기 쪽들). 쪽 수와 쪽 크기(표시 단위)와 손실을 보여 주고(PDF는 그리지 않음), 동의를 받고, `chemifree.pdf`로 저장한다. Page setup 카드의 **Print (PDF)**는 그 형식을 골라 같은 흐름을 돌린다. 동의가 필요하면 제안을 보이고 수락 뒤 내려받는다. 내려받기 재확인이 동의를 다시 시작해도 인쇄 의도를 유지하도록, `useConsentedExport`의 download가 `saved`·`restarted`·`failed`를 돌려준다. 인쇄 대화상자와 새 탭은 없다. 같은 PR에서 S4a 계약의 PDF 결과에 잘못 적힌 `view_box`를 지웠다(서비스는 돌려주지 않음). 시험: `web-pdf-export-client-check.mjs`(test:client), 브라우저 `web-pdf-export-check.mjs`(`test:browser:pdf-export`, CI 단계), export-card smoke의 실제 서버 PDF 내려받기(`%PDF-`). 다음: S5(region 내보내기: drawing·page·selection).

## P40 S4a: PDF 내보내기 (HTTP·CLI·MCP)

결정(2026-12-08): 사용자가 krilla·krilla-svg로 SVG 내보내기를 그리기로 정했고(usvg/resvg 0.47 트리 공존), 인쇄는 PDF 내려받기다. 나머지는 조언자 둘이 일치했다. `document.export` `format: "pdf"`은 페이지 설정이 있으면 칸마다 한 쪽을 만든다. 빈 칸도 넣고, 행 우선 순서이며, 쪽 크기는 칸이고, 칸 원점으로 옮긴 뒤 칸으로 자른다. 설정이 없으면 SVG view box 크기의 한 쪽이다. 거절 코드는 `pdf_empty_drawing`, `pdf_too_large`(한 변 14,400pt 초과, 또는 응답 8 MiB 초과), `pdf_render_failed`, `pdf_writer_unavailable`(unsupported)다. 손실은 SVG 손실(page_setup 제외) + `pdf_page_crossing`·`pdf_off_grid`(동의 필요, S2 page_units에서 계산) + PNG의 글꼴 손실(같은 코드)이고, digest는 PDF 바이트를 포함한다. 구성: 포트 `crates/application/src/pdf.rs`(`PdfWriter`), 연산 `operations/pdf.rs`, providers `KrillaPdfWriter`(`crates/providers/src/pdf.rs`), 공유 글꼴 모듈 `crates/providers/src/fonts.rs`(래스터화기와 함께 씀, PDF는 fontdb 0.23에 따로 적재), host 연결. 글자는 실제 텍스트로 넣고, 날짜가 없고 id는 내용 해시라 바이트가 결정적이다. 래스터화기와 같은 글꼴을 고르는지 시험한다. 모델 `chemifree-pdf-1`. MCP 내보내기 도구가 pdf를 받는다. 시험: `crates/providers/tests/pdf_writer.rs`, `crates/application/tests/pdf_export.rs`, conformance `pdf-export-pages`·`pdf-export-refused`, contract-smoke의 HTTP=CLI PDF 왕복(프로세스 간 결정성). 한계: 쪽마다 전체 그림을 다시 그려 칸이 많으면 파일이 커지고, 시간 제한은 없다. 다음: S4b(웹 Export 카드 PDF·Print).

## P40 S3: 웹 페이지 설정 카드와 페이지 격자

결정(2026-12-08): 조언자 일치 항목에 더해, 사용자가 처음 격자를 한 칸으로, 위치를 오른쪽 카드로 정했다. Pages 스위치를 켜면 `set_page_setup` 하나를 보낸다(A4 세로, 여백 36pt, 1×1, 원점은 현재 `render.scene` view box 왼쪽 위에서 여백을 뺀 값의 정수 pt 내림, 빈 그림이나 배치가 없으면 (0,0)). 끄면 null을 보낸다. 원점 필드는 없다. 카드(`apps/web/src/components/page-setup-card.tsx`, 도우미 `editor/page-setup.ts`)에서 프리셋·방향·Custom 크기·여백·행/열을 표시 단위로 고친다. 변경마다 최신 스냅샷에서 만든 전체 설정을 보내고, 최신과 같으면 보내지 않는다. 앞선 값으로 되돌려 입력해도 큐에서 최신과 비교하므로 마지막 입력이 이긴다. 페이지 목록(1부터 센 이름, 멤버·crossing·off-grid 수)이 있고, Move/Duplicate는 계획을 보여 준 뒤 Confirm으로 실행한다. 캔버스는 설정이 있으면 `render.scene`을 요청하고, `editor/page-grid.tsx`가 `pages`만으로 칸·인쇄 영역·crossing 칸을 그린다. Fit은 칸을 포함하고, 상태 줄과 배치 실패 문구가 있다. 스타일 설정의 숫자 입력은 `LengthInput`으로 뽑아 함께 쓴다. 시험: `web-page-scene-client-check.mjs`, `web-page-setup-client-check.mjs`(test:client), 실제 서버 브라우저 검사 `web-pages-check.mjs`(`test:browser:pages`, CI 단계). 다음: S4(PDF, krilla).

## P40 S2: 페이지 소속과 페이지 이동·복제

결정(2026-12-08): 조언자 둘이 일치한 것은 그대로 쓰고, 갈린 것은 사용자가 Opus 안을 골랐다. 소속은 SVG가 그리는 `DrawingLayout`의 잉크로 정한다. 단위는 루트 instance의 연결 성분(`{instance, atoms}`)과 바깥 그래픽·이미지·캡션·그룹(`{object}`)이다. 단위는 가장 많이 겹치는 칸에 속하고(같으면 행 우선 번호가 작은 칸), 잉크가 그 칸의 인쇄 영역을 벗어나면 crossing, 겹치는 칸이 없으면 off_grid다. `render.scene`이 `pages`를 돌려준다(설정이 없으면 null, `chemifree-scene-5`). `not_laid_out`에서는 `page_setup`이 빠졌고, SVG·PNG 손실에는 남는다. 새 연산 넷: `document.page_move_plan`·`page_move`는 두 칸을 맞바꾸고(빈 칸이면 한쪽 이동), `document.page_duplicate_plan`·`page_duplicate`는 빈 칸으로 복사한다. 화학 구조는 그래프 클립보드 경로로 같은 그래프에 새 원자·결합이 되고, 객체는 장면 클립보드 경로를 쓴다. 입력은 `{document_id, expected_revision, from, to, selection_before?}`이고, 템플릿 교체 선례대로 계획은 읽기 전용이며 실행은 트랜잭션 하나다. 거절 코드는 `page_setup_missing`, `page_index_out_of_range`, `page_same_cell`, `page_crossing_unit`, `page_coordinate_limit`, `page_target_not_empty`이고, 복제는 클립보드 경로의 거절(instance 둘 이상, 이미지, 캡션, 압축 약어 표시, 그룹 안 instance)도 그대로 받는다. MCP는 네 연산을 NOT_EXPOSED에 이유와 함께 넣었다. 시험: `crates/application/tests/page_scene_units.rs`·`page_move.rs`·`page_duplicate.rs`. 다음: S3(웹 페이지 설정·경계 표시·이동/복제 컨트롤).

## P40 S1: 페이지 설정 모델과 네이티브 v32

사용자 결정(2026-12-08)을 따른다. 조언자 둘이 갈린 페이지 의미는 사용자가 Opus 안을 골랐다. 페이지는 하나의 캔버스 위 같은 크기 칸의 격자이고, 페이지가 객체를 소유하지 않으며 그래프는 하나다. 새 설정의 기본은 A4 세로·여백 36pt다. PDF는 krilla+krilla-svg로 SVG에서 만들고 resvg 0.47 트리를 함께 둔다. 인쇄는 PDF 내려받기로 대신하고, 내보내기에 region(drawing·page·selection)을 더해 P39의 crop을 닫는다. 순서는 S1 모델·v32 → S2 페이지 연산·render.scene 페이지 사각형 → S3 웹 → S4 PDF → S5 region → S6 마감이다. 이번 S1에서는 도메인 `page_setup` 모듈(`Preset`, `PageSetup`, 검증 10단계와 `page_setup_invalid`)을 만들었다. 문서는 선택적 `page_setup`을 갖고, orientation은 파생해서 스냅샷에만 보고한다. 명령 `set_page_setup`(null이면 제거)은 원자적이고 undo·replay가 되며 바뀐 것이 없으면 no-op이다. 설정과 분리했기 때문에 클립보드 settings match, 템플릿, 환경설정은 그대로다. 스냅샷에는 `page_setup`이 늘 실린다(없으면 null). 네이티브 v32는 현재 상태와 모든 undo/redo 항목에 `page_setup`(변경은 `{before, after}`)을 싣는다. v1–31은 키를 금지하고 설정 없음으로 읽으며, v33은 거절한다. 내보내기는 제목을 손실로 보고하는 곳(SVG·PNG·render.scene, CDXML/CDX, SMILES)에 `page_setup` 손실(동의 불필요)을 더했다. 연산 카탈로그에 `set_page_setup` 명령 행을 더했다(66행). clippy `result_large_err` 때문에 `ApplicationError`의 `invalid_stereo_group`·`invalid_aromaticity`와 새 page setup 사유를 `invalid_reason` 하나로 합쳤다(동작 같음). 시험: `crates/domain/tests/page_setup.rs`, `crates/providers/tests/page_setup_format.rs`, `crates/application/tests/page_setup_wire.rs`, 버전 고정 시험·스크립트 31→32 정리, 명령 스키마 corpus 갱신. 다음: S2(페이지 연산과 render.scene 페이지 사각형).

## P39 마감 기록

P39(PNG와 기본 이미지 export)를 문서화한 한계와 함께 `done`으로 닫았다(2026-12-08). 납품은 #312(S1 서비스)와 #313(S2 웹·이미지 복사·다른 raster 형식 거절)이고, 마지막 코드 납품은 #313(병합 `2e40af34`, main CI 47973929681 성공)이다. 근거와 한계는 `docs/verification/p39-completion.md`에 있다. 여기에는 범위를 읽은 방식, 수락 기준별 근거, 벡터·raster 비교 기준(SVG는 바이트·구조·parity로, PNG는 크기·모서리·표본 픽셀·글꼴 선택과 버전에 묶인 checksum으로 비교하고 버전 간 바이트 비교는 하지 않음)이 들어 있다. 추적: RENDER-02가 partial이 됐다. 새 부분 RENDER-02.png(implemented)를 두고, RENDER-02.rest의 후속에서 P39를 뺐다(crop·선택 내보내기와 다른 raster 형식은 P40 등). 다음 트랙 순서는 P40(페이지·PDF; 첫 PR은 문서 모델 확장), 그다음 P36, P37이다. P40의 '페이지' 의미는 시작할 때 조언자 둘에게 묻는다(열린 결정 (c)).

## P39 S2: 웹 PNG 내려받기와 이미지 복사

독립 조언자 둘이 일치했고 사용자가 정했다(2026-12-08). crop·선택 영역 내보내기는 P39에서 만들지 않고 P40으로 넘긴다. PNG와 복사는 언제나 그림 전체다. 웹 Export 카드에 **PNG picture**를 더했다(`apps/web/src/components/png-export-panel.tsx`, 도우미 `lib/png-export.ts`, 클라이언트 `exportPng`, 엄격한 응답 읽기는 `document-contract/interchange.ts`). 설정은 Resolution(dpi 72–600, 기본 96)과 Background(Transparent·White)다. 설정을 바꾸면 흐름을 다시 마운트해 준비된 그림, 동의 제안, 늦은 응답을 버린다(digest가 둘을 포함). SVG와 같은 `useConsentedExport` 규칙을 쓴다. 미리보기는 흰 바탕 위 `<img>`이고(검은 잉크가 어두운 테마에서도 보이게 하려는 것, 파일 배경은 그대로), 크기·손실을 보여 주고 `chemifree.png`로 저장한다. **Copy PNG image**는 준비·동의된 현재 그림만 클릭 안에서 await 전에 `ClipboardItem`으로 쓴다. 지원이 없거나 거절되면 Download PNG를 쓰라고 알리고, 텍스트로 대신하지 않는다. 서비스에서는 jpeg·jpg·gif·bmp·tiff·tif·webp(소문자)를 import·export 모두 `unsupported_format`으로 거절한다(전에는 `invalid_request`). 형식 설명에도 다른 raster 형식은 지원하지 않는다고 적었다. 같은 PR에서 SVG 패널 설명의 낡은 문장(라디칼·부착점·약어 표시가 빠진다)을 고쳤다. 시험: `scripts/web-png-export-client-check.mjs`(test:client), 브라우저 `scripts/web-png-export-check.mjs`(`test:browser:png-export`, CI 단계 추가; 클립보드는 흉내), `web-export-formats-client-check.mjs`·`web-client-check.mjs` 갱신, `png_export.rs`의 다른 raster 형식 시험을 `unsupported_format`으로 바꿨다. 다음: P39 마감 기록(벡터·raster 비교 기준, 한계).

## P39 S1: PNG 내보내기 (HTTP·CLI)

사용자 결정(2026-12-08, 조언자 불일치를 사용자가 정함): 래스터화는 resvg 0.50으로 지금의 SVG 내보내기를 그대로 그린다(Opus 의견). 글꼴은 서비스에 함께 넣는다. sans-serif는 Geist Regular·Medium(웹이 쓰고 글자 표를 잰 글꼴), serif·monospace는 Liberation Serif·Mono Regular이고 모두 OFL-1.1이다. 시스템 글꼴은 쓰지 않는다. 구성: 애플리케이션 포트 `Rasterizer`(`crates/application/src/raster.rs`), providers 구현 `ResvgRasterizer`(`crates/providers/src/raster.rs`, `include_bytes!` 글꼴 네 개, `data:`가 아닌 이미지 href는 아무것도 그리지 않고 파일을 읽지 않음), host 연결, 연산 `crates/application/src/operations/png.rs`·`png_losses.rs`, 그린 글자 목록 `svg/text_runs.rs`. resvg의 `raster-images` 기능을 켜서 문서의 PNG 이미지도 그린다(gif·image-webp·zune-jpeg가 딸려 옴, MIT/Apache). 매개변수는 dpi 72–600(기본 96)과 background transparent·white다. 한 변 16,384px나 면적 67,108,864px를 넘으면 할당 전에 `png_too_large`, 빈 그림은 `png_empty_drawing`이다. 응답 전체는 8 MiB(MCP 응답 한도) 안이어야 하고 넘으면 `png_too_large`, 래스터화기가 없으면 `unsupported`(`png_rasterizer_unavailable`)다. 손실은 같은 스냅샷의 SVG 손실 + `raster_font_substituted`(동의 불필요; 없는 굵기·기울임, 글자별 대체 글꼴) + `raster_glyph_missing`(동의 필요)이고, digest는 PNG 바이트를 포함한다. MCP 내보내기 도구가 png·dpi·background를 받는다. 모델 `chemifree-png-1`, 글꼴 묶음 `chemifree-raster-fonts-1`. 시험: `crates/providers/tests/raster_png.rs`(픽셀·IHDR·배경·이미지·글꼴 선택·대체·고정 checksum), `crates/application/tests/png_export.rs`, conformance `png-export-drawing`·`png-export-refused`(127개), contract-smoke의 HTTP=CLI PNG 왕복. 한계: 고정 checksum은 resvg 0.50·tiny-skia 0.12·x86_64에 묶이고, 최대 크기에서 268 MB 픽셀 버퍼를 요청 스레드에서 쓰며 시간 제한·취소는 없다. 다음: P39 S2(웹 내려받기, 클립보드 이미지 복사).

## P38 마감 기록 (T3)

P38(공통 장면 renderer와 SVG export)을 문서화한 한계와 함께 `done`으로 닫았다(2026-12-08, P82 S6 선례의 기록 PR). 납품 PR은 #225·#226·#232·#244·#247과 T3의 #305–#310이다. 마지막 코드 납품은 #310(병합 `64d3749e`, main CI 47864516406 성공)이다. 근거와 한계는 `docs/verification/p38-completion.md`에 있다. 읽은 방식은 이렇다. '공통 renderer'는 Rust 배치(`render.scene`)가 그래픽·이미지를 SVG와 웹에 함께 그리는 것이고, 글자 기하는 TS에 두고 parity로 묶는다. 'transform'은 선택 변환과 이미지 방향이다. 'clip·레이어'는 P36으로 넘겼다(조언자 일치). glyph·Unicode 대조는 글꼴 엔진(P38b3)이 필요해 하지 않았다. 추적 변경: CODEC-06.rest·RENDER-01.rest·STYLE-01.rest의 후속에서 P38을 빼고, 글꼴 엔진과 일반 벡터 출력은 맡는 열린 행이 없다고 적었다. RENDER-01.svg-export 요약도 T3 납품을 반영했다. 요구사항 상태는 바뀌지 않는다. M1 설명과 T3 트랙 설명도 고쳤다. 다음: PNG(P39). 시작할 때 Opus·Sonnet이 래스터화 crate(예: resvg/tiny-skia)를 라이선스·크기·글꼴 처리로 비교하고, 일치하면 진행한다(사용자 결정).

## T3 R4b: 이미지 90° 단위 회전·뒤집기와 네이티브 v31

R4a가 그리던 이미지 방향을 실제로 만들 수 있게 했다. 이미지(또는 이미지를 담은 그룹)가 있는 선택은 90°의 배수 회전(360으로 정규화한 뒤)과 가로·세로 뒤집기를 받는다. 이미지 상자는 사각형 모서리처럼 정확히 옮겨지고(새 원점은 성분별 최솟값, 홀수 회전이면 너비·높이를 바꿈), 방향은 D4 합성 함수 하나(`SelectionTransform::image_orientation`, 내부 `PreparedTransform::orientation`)로 계산한다. 시험은 8방향 × 모든 변환에서 R4a의 행렬표와 '변환 뒤 그림 = 그림에 변환을 적용한 것'을 대조한다. 다른 각도는 전체 트랜잭션을 `image_unsupported`로 거절하고, 0°와 같은 회전은 기존 규칙대로 변경 없는 트랜잭션이다. `document.transform_plan` 결과에 `images: [{ object, before: { origin, size_pt, orientation }, after }]`가 생겼다(graphics 뒤, ID순). 네이티브 문서·draft는 v31이 됐다. 이미지 상태(현재·undo·redo)에 `orientation`이 필수이고, v1–30은 그 키를 금지하며, v30 이미지는 항등으로 읽고, v32는 그대로 거절한다. 원본 바이트 보관은 기존 경로를 쓴다. 웹 회전·뒤집기 컨트롤은 이미지 선택에서 90° 배수와 뒤집기를 보내고, 다른 각도는 그대로 막는다. 도움말 세 곳(`selection-rotation-form.tsx`, `embedded-image-panel.tsx`, `document-workspace.tsx`)을 새 규칙으로 고쳤다. 렌더링 출력은 바뀌지 않아 모델 id는 그대로다(`chemifree-svg-6`, `chemifree-scene-4`). 이미지 클립보드는 계속 거절한다. 시험: `crates/domain/tests` D4 대조, `transform_plan`·트랜잭션 시험, `crates/providers/tests/image_orientation_format.rs`(v31 왕복, v30 읽기, v1–30 키 거절, v32 거절, 변이 포함), 버전 고정 시험·스크립트 30→31 정리, 예전 거절 시험은 45°로 바꿈. 다음: P38을 문서화한 한계와 함께 닫는 기록 PR(P82 S6 선례).

## T3 R4a: 이미지 방향(orientation) 모델과 그리기

사용자 결정(2026-12-07): R4는 이미지 회전만 한다. 방향은 90° 단위 회전과 뒤집기로 제한하고(사각형·타원 선례), 다른 각도는 계속 `image_unsupported`로 거절한다. 잘라내기·레이어는 P36으로 넘겼다(조언자 둘 일치). 사용자 라벨 Et·조각 표시는 P38b3까지 손실로 둔다. P39의 래스터화 crate는 시작할 때 조언자 둘이 비교한다. 플래너가 R4를 둘로 나눴다(약 20단계). R4a(이 PR)에서 도메인 `Image`가 `orientation: ImageOrientation { quarter_turns: 0..=3 (시계 방향), reflected }`(기본 항등)을 갖는다. 뜻은 이미지 자기 좌표에서 상자 중심을 기준으로 PNG를 먼저 좌우로 뒤집고(`reflected`) 그다음 돌리는 것이다. `origin`·`size_pt`는 그대로 화면의 축 정렬 상자이고, 이동·기하 편집은 방향을 유지한다(`Image::translated`가 방향을 지우던 경로를 고침). 스냅샷의 이미지에 `orientation`이 늘 실리며(입력 필드 아님), `render.scene` 이미지 항목에도 실린다. SVG는 항등이 아닌 이미지를 원점의 국소 사각형과 정수 matrix(8가지 중 하나)로 쓰고, 항등 이미지는 바이트가 그대로다. 웹 캔버스(`scene-image.tsx`)도 같은 표로 그리며, hit·선택 사각형은 화면 상자 그대로다. 모델: `chemifree-svg-6`, `chemifree-scene-4`. 이 PR에서는 방향을 만들 입구가 없다(변환은 여전히 이미지를 거절하고 저장은 v30). 시험: `crates/domain/tests/image_orientation.rs`, `crates/application/tests/svg_image_orientation.rs`(골든 `image-orientations.svg`·`image-orientations-layout.json`, 8방향), `scripts/web-image-orientation-client-check.mjs`(40, `test:client`에 추가). 다음: R4b(네이티브 v31, D4 합성 함수로 90° 단위 회전·뒤집기 허용, `document.transform_plan`의 이미지, 웹 회전·뒤집기 컨트롤). 그다음 P38을 문서화한 한계와 함께 닫는 기록 PR.

## T3 R3b: Rust가 꾸밈 없는 'Et' 약어 표시를 그림

독립 조언자 둘(Opus, Sonnet)이 일치한 범위: 라벨이 정확히 `Et`이고 라벨 꾸밈(굵게·기울임·밑줄·외곽선·그림자)이 없는 Et 약어 표시만 그린다. 웹 `compactLabel`이 글자 표 분기를 타는 바로 그 경우다. 앵커에 `Et`(라벨 크기, 굵기 500, 한 run), 상자는 글자 표 폭+양쪽 1pt, 높이는 라벨 크기의 0.65 위·1.3 전체(여백 없음)이고 탄소 앵커도 라벨이 된다. 끝 원자와 그 원자에 닿는 결합은 그리지 않고 view box에서 빠지며 경계 결합은 Et 상자에서 잘린다(웹 `compactView`와 같음). 이 표시는 `abbreviation_display` 손실에서 빠진다. 나머지 표시(사용자 라벨, 조각 표시, 라벨 꾸밈 중의 표시)는 웹이 브라우저 글꼴로 재므로 지금처럼 전체 그래프와 표시별 동의 손실로 남는다. 그리는 규칙은 `svg.rs`의 `draws_abbreviation` 하나로 배치와 손실이 함께 쓴다. 모델: `chemifree-svg-5`, `chemifree-scene-3`(배치 필드는 그대로, 내용만 바뀜). Et 표시가 없는 그림의 바이트는 그대로다(기존 골든 16개 변경 없음). 화학 내보내기(MOL/SDF·SMILES·CDXML/CDX)는 바뀌지 않는다. 웹 캔버스도 바꾸지 않았다. 시험: 골든 3개 추가(ethyl-display sans-serif 12, ethyl-display-serif serif 18, ethyl-display-mixed: Et만 그리고 'Ethyl'·조각 'iPr'은 손실; 총 19개)와 parity 갱신, parity 검사가 웹 `compactView`/`ethylLabel` 결과(숨긴 원자·결합, Et run·상자, 잘린 경계 결합)를 Rust 배치와 정확히 비교, 새 `svg_ethyl_display.rs`·`svg_ethyl_display_goldens.rs`. 열린 결정(조언자 불일치, 사용자에게 제안 예정): 사용자 라벨·조각 표시를 글자 표 측정(예약 상자)으로 그릴지(Opus: 문서화하고 지금 진행) 아니면 글꼴 엔진 P38b3까지 기다릴지(Sonnet). 다음: R4(잘라내기·레이어·이미지 회전으로 P38 마감).

## T3 R3a: Rust 라벨이 라디칼 점·부착점 표시를 그림

R3(Rust 배치 빈틈)는 독립 조언자 둘(Opus, Sonnet)의 일치 의견대로 R3a(라디칼 점·`?`·부착점)와 R3b(Et 약어·조각 표시)로 나눴다. R3a에서 Rust 라벨 배치(`crates/application/src/svg/label.rs`)가 `apps/web/src/editor/label.ts`의 `layout()`과 같은 상수·위치로 라디칼 점(doublet 점 하나, singlet 점 둘, triplet 고리 둘, unknown 점과 `?`)과 `ap1,2` 표시를 만들고, 점 상자(반지름+0.5)와 표시 상자를 라벨 상자에 합친다. 그래서 이런 원자에서는 결합이 커진 상자에서 잘린다(웹과 같음). 라벨 크기에 따라 함께 배율된다. SVG는 점을 `circle`(고리는 채움 없음, 선 두께 round(r·3/7))로, `?`·`ap…`를 7pt 굵기 400 텍스트로 쓴다. 색은 내보내기 규칙대로 검정이다(캔버스는 흐린 테마색이며, 이 차이는 계약에 적었다). `render.scene`의 각 라벨에 `marks`·`dots`가 생겼다. SVG 손실 `radical_mark`·`attachment_point_mark`를 없앴다(표 15개). 그래서 이전에 이 둘을 포함한 `loss_digest`는 맞지 않는다. 모델 id: `chemifree-svg-4`, `chemifree-scene-2`(웹 `render-scene.ts`의 상수 포함). 글자 표 `chemifree-label-advance-1`은 그대로다(`?`·a·p·쉼표·숫자가 세 글꼴 모두 표에 있음). 라디칼·부착점이 없는 그림의 SVG 바이트는 그대로다(기존 골든 13개 변경 없음). 웹 캔버스는 바꾸지 않았다(기존 TS 종류는 P38b3까지 동결, parity로 묶음). 시험: 골든 문서 3개 추가(radicals sans-serif 12, attachment-points serif 18, marks-hydrogens-left monospace 9; 총 16개)와 parity 갱신, `scripts/svg-parity-client-check.mjs`가 점·표시를 label.ts와 비교(약어 표시 거절은 R3b까지 유지), 새 `crates/application/tests/svg_label_marks.rs`(9)·`svg_label_marks_operations.rs`. 손실·digest가 필요했던 기존 시험·스모크는 굵은 라벨(`label_typography`)로 바꿨다. 한계: 굵게·기울임·외곽선 라벨에서 웹은 기호 상자를 임시 metric으로 잡아 점 위치가 내보내기와 다를 수 있고, 이는 기존 `label_typography` 손실 안이다. 다음: R3b(Et 약어·조각 표시; 표에 없는 글자가 있는 표시는 표시마다 `abbreviation_display` 동의 손실로 남김).

## T3 R2: 웹이 그래픽·이미지를 `render.scene` 배치로 그림

웹 캔버스가 장면 그래픽(선·사각형·타원·화살표·다각형·3차 스플라인)과 PNG 이미지를 TS 기하 대신 `render.scene` 배치로 그린다. 원자·결합·라벨·캡션은 TS 그대로다. 구성: 계약 읽기 `apps/web/src/lib/document-contract/render-scene.ts`(엄격, 알 수 없는 필드 무시, 알 수 없는 객체 종류·표시 모양 거절), 실행기 `apps/web/src/editor/scene-layout.ts`(문서 id·revision·서비스 세대로 한 번씩 요청, 화면 스냅샷과 맞지 않는 응답은 버림, 문서 전환 시 초기화), 훅 `hooks/use-scene-layout.ts`, 그리는 쪽 `editor/scene-graphic.tsx`. 결정(독립 조언자 둘 일치): 그래픽·이미지가 있는 스냅샷만 요청하고 없으면 배치·실패 상태를 지운다; 실패는 'Atom and bond movement' 줄 뒤의 `role=status` 줄 "Graphics and images could not be laid out (…)."; `graphic-marks.ts`는 생성 미리보기와 선·화살표·사각형·타원 끝점 드래그 미리보기에만 남고, 놓은 뒤에는 새 revision의 배치가 오거나 실패할 때까지 미리보기를 유지한다. 이동 드래그는 마지막 배치를 옮겨 보여 준다. `translatedGraphicObject`는 지웠다. 검사: 새 client 검사 2개(`web-render-scene-`, `web-scene-layout-client-check.mjs`, `test:client`에 연결), 그래픽·이미지 브라우저 검사 11개와 브라우저 smoke를 샌드박스 안 시스템 Chrome으로 통과. 한계: 새 그래픽은 render.scene 왕복 뒤에 보인다; 배치 대기 중인 객체를 다시 끌면 첫 이동만큼 잠시 돌아갔다가 배치가 오면 맞춰진다; 그래픽과 함께 옮긴 캡션은 놓은 뒤 트랜잭션 왕복 동안 원래 자리로 보인다(기존 동작); 화살촉 꼭짓점은 Rust와 TS가 1e-6 이내로만 같다.

## T3 R1: `render.scene` 실행 (T3 시작)

사용자 요청으로 T3(편집기 출력)를 시작했다(2026-12-07). 순서는 독립 조언자 둘(Opus, Sonnet)의 계획을 합친 lead 제안을 사용자가 승인한 것이다: `render.scene` → 웹이 그래픽·이미지를 `render.scene`으로 그림 → Rust 배치 빈틈(라디칼·부착점·약어·조각 표시) → 잘라내기·레이어·이미지 회전으로 P38 마감(한계 포함) → PNG(P39) → 페이지·PDF(P40) → P36 → P37. 글자 있는 원자·결합·라벨 기하는 글꼴 엔진(P38b3) 전까지 TS에 둔다. 나중에 정할 것: P38b3 일정·글꼴, 래스터/PDF crate와 라이선스, P40의 페이지 의미, P36 마감 기호 범위, P37 3D 좌표 저장.

R1: `render.scene`(`{ document_id }`, 읽기 전용)이 SVG 내보내기가 그리는 배치(`DrawingLayout`)를 데이터로 돌려준다: `model: chemifree-scene-1`(SVG_MODEL은 그대로), `font_table`, `view_box`, `snapshot`, `layout`, `not_laid_out`(SVG 손실 코드에서 `chemical_graph`를 뺀 정보). 배치는 `layout_and_view_box`로 한 번만 계산하고 SVG 골든은 바이트 그대로다. 웹 변경 없음. MCP는 `NOT_EXPOSED`(16개)에 이유를 적었다. 시험: `crates/application/tests/render_scene.rs`(parity 문서 13개의 배치가 SVG 쪽과 같음, 수치 유한, 오류), 적합성 사례 2개, contract smoke의 HTTP=CLI 비교. 한계: 배치에 결합 선 굵기·라벨 글꼴 이름이 없고(웹이 그릴 때 필요하면 R2에서 더함), 캡션 밑줄은 속성으로만 있고 선 기하가 없다.

## 추적 연산 이름 분리 (P82 뒤 정리)

`docs/traceability/requirements.json`의 `operations`는 명세 operations.json의 이름만 담는다고 정의돼 있는데, #115부터 Chemifree에만 있는 연산 이름 8개(chem.stereo, chem.cip, document.clipboard_* 4개, document.template_replace·_plan)가 들어가 명세 비교(`CHEMIFREE_SPEC_DIR`)가 9건 실패했다(CI는 명세 없이 돌아 드러나지 않았음). 독립 조언자 둘(Opus, Sonnet)의 일치 의견대로 이 이름들을 새 선택 필드 `catalog_operations`로 옮기고, 검사가 명세 없이도 그 이름을 `crates/domain/src/operation.rs`의 연산 ID와 대조한다(형태·중복·겹침 규칙 포함). 명세 비교는 0건이 됐다. CI는 명세 없이 돌기 때문에 같은 어긋남이 다시 생겨도 CI가 잡지 못한다. 추적 파일을 고칠 때는 로컬에서 `CHEMIFREE_SPEC_DIR`로 명세 비교를 한 번 돌린다(명세 위치: private/SESSION_CONTEXT.ko.md). 시험 6개 추가(52→58), 변이 13개. 같은 정리에서: 샌드박스 러너가 매 실행 복사본 안에서 merge-base 대비 바뀐 파일과 미추적 파일을 touch해 공유 빌드 캐시의 시각 기반 재사용을 막고(로컬 도구, 저장소 밖), 병합된 원격 브랜치 `docs/relax-input-and-review-policy`를 지웠다. 병합 없이 닫힌 PR 브랜치 22개와 PR 없는 `feat/p22-cdxml-batch3`은 소유·완료가 불확실해 남긴다. 사용자 결정 대기: 이슈 #106에 P41 종료 댓글을 남길지, T3 시작.

## P82·P41 완료 기록 (T2 끝)

P82(로컬 MCP 도구·리소스 어댑터)는 문서화한 범위 안에서 끝났다(2026-12-07): S1 #294, S2 #295, S5 #296, S4 #297·#299·#300·#301, S3 #302, S6(이 기록). '요약/상세 결과'는 사용자 결정(2026-12-06)으로 요약 줄과 전체 `structuredContent`로 충족했다. '등록 연산 제공'은 플래너의 읽기다: 모든 연산을 카탈로그로 찾을 수 있고, 실행 가능한 연산마다 도구가 있거나 `NOT_EXPOSED`에 이유가 있다(시험이 강제). 사용자가 원하면 도구를 더 열 수 있다. 한계(맡은 열린 행 없음): `NOT_EXPOSED` 15개 연산, 다른 이름 저장·이름 바꾸기·삭제·복구·`discard_unsaved`·선택, 분석 도구 인자의 손 작성 스키마, 웹 응답 guard(S4 D8), 리소스 구독, 실제 client 검사(`npm run test:mcp`)는 `npm run check` 밖(CI 브라우저 job과 로컬 실행). 마지막 코드 납품 #302 `bd84fb08`, main CI run 47696503089 성공. 근거: `docs/verification/p82-completion.md`.

P41은 사용자 결정(2026-12-06)으로 문서화한 한계로 닫았다(#105·#234·#248·#252–#255·#263–#267). 마지막 코드 납품 #267 `09f66b3a`, main CI run 43402196009 성공. 작업 자원·진행 상태·메모리 예산은 없고, CLI는 취소할 수 없으며(시간 제한만), 잠금 안 저장소 I/O 이동(설계 선행)과 `chem.validate`, `chem.inchi` B·D안은 한계로 남는다(이슈 #106, 가장 가까운 행은 P86). 근거: `docs/verification/p41-completion.md`.

추적: `API-01.5`(시간 제한·취소 계약)는 요약이 납품된 동작만 말하므로 implemented가 됐고, MCP 어댑터를 `API-01.7`(implemented)로 더했다. `.rest` 부분들과 선언 경로 `client_integration`의 후속에서 P41·P82를 뺐다. 요구사항 상태는 바뀌지 않는다. 로드맵: P82·P41 `done`(delivered 포함), T2 끝. T0–T2의 행은 모두 끝났다. 다음 트랙(T3 편집기 출력)은 사용자 요청으로 시작한다.

## P82 S3: MCP 리소스 (T2)

`chemifree-mcp`가 도구 18개와 함께 읽기 전용 MCP 리소스를 낸다(행 제목의 '리소스'). 고정 리소스 셋 — `chemifree://capabilities`(연산 카탈로그), `chemifree://documents`(문서 목록), `chemifree://schema/commands`(S4 PR3에서 넣은 생성 명령 스키마 그대로) — 과 템플릿 `chemifree://documents/{document_id}`(문서 스냅샷)다. 카탈로그·목록·스냅샷의 내용은 같은 읽기 도구의 `structuredContent`와 같은 JSON이고(스키마는 파일 그대로), 읽기는 도구와 같은 client(세션, 401 재시도, 서버 identity, 8 MiB 한도, 오류 문구)로 간다. `resources/list`는 고정이라 서버를 부르지 않는다. URI는 정확히 일치해야 하고 문서 id는 서버 규칙(`DocumentId::parse`)을 요청 전에 지켜야 한다(규칙은 `apps/mcp/src/resources.rs`에 복사하고 경계 시험으로 묶음). 구독과 `listChanged`는 없다(서버 push 경로가 없음). 오류: 모르는 URI·잘못된 id는 `resource_not_found`, 서버 호출 실패는 도구 문구의 `internal_error`, 도구가 오류로 보는 응답은 `document_not_found`면 `resource_not_found`, 아니면 `internal_error`(응답을 data로). `get_info`를 손으로 써서 이름·버전·instructions는 그대로다. 시험: `apps/mcp/tests/resources.rs` 9개(실행 중 API 2, 닫힌 포트 4, 가짜 서버 2, 호출 없음 1), `tests/stdio.rs`의 리소스 메서드 단계, 실제 SDK client 검사 `scripts/mcp-resource-check.mjs`(`npm run test:mcp`에서 호출). 한계: 리소스 읽기는 대응 도구만큼만 읽기 전용이다(스냅샷 읽기가 문서를 세션 표에 열 수 있음). 기록: `docs/verification/p82-s3-mcp-resources.md`. 다음: S6(완료 기록). 후속 메모: 샌드박스 러너의 공유 빌드 캐시는 파일 시각으로 최신 여부를 정하므로 lead는 게이트 전에 바뀐 파일을 touch한다.

## P82 S4 PR4: 웹 TypeScript `Command` 타입 대조 (T2, S4 마지막)

`scripts/command-schema-web-check.mjs`(`npm run test:command-schema-web`, `test:command-schema` 바로 뒤)가 corpus 사례마다 `export const c<k>: Command = <값>`을 임시 디렉터리에 쓰고 웹이 쓰는 TypeScript(6.0.3)로 `apps/web/tsconfig.app.json` 옵션 그대로 컴파일한다. 값은 새 객체 리터럴이라 초과 속성 검사가 적용되고, 사례는 자기 변수 이름이나 값에서 시작하는 진단으로만 거절로 센다(그 밖의 진단은 따로 문제). raw 사례 10개는 명시 규칙으로 빼고 센다. 웹과 serde가 다른 사례 15개에 `web` 재정의를 붙였다(문서에 없는 serde 형태 6, 숫자 표기 2, serde가 선택으로 읽거나 기본값을 주는 필드를 웹이 요구 7). 웹 버그로 본 것은 없다. 웹 타입이 받아들이는 사례가 없던 명령 5개의 '전체 웹 형태' 사례, 질의 원자·결합 사례 3개, 목록 일부만 준 `transform_selection`, `negated` 없는 질의 목록, 리뷰 뒤 수소 개수·캡션 shadow 규칙을 웹이 받고 거절하는 짝 사례 4개를 더해 corpus는 171개다. 웹 검사에는 명령별 수락·거절 사례 규칙이 따로 없다(지금은 54개 명령 모두 있음). 단위 시험 27개, 변이 6개(lead 재확인 3개). 이로써 S4(스키마 생성·serde corpus·ajv·MCP·웹 타입)가 끝났다. 남은 것: 웹 응답 guard(D8)는 후속. 한계: 공유 빌드 캐시가 파일 시각으로 최신 여부를 정해서, 편집 중에 빌드된 시험 바이너리가 재사용될 수 있다(lead는 게이트 전에 바뀐 파일을 touch한다). 기록: `docs/verification/p82-s4-command-schema.md`의 PR4 절. 다음: S3(MCP 리소스), S6(완료 기록).

## P82 S4 PR3: MCP `commands`에 생성 스키마 (T2)

`chemifree_document_transaction`의 `commands`는 이제 배열이고 그 `items`는 생성 명령 스키마다(54개 명령의 `oneOf`). `apps/mcp`는 검증된 `commands.schema.json`을 `include_str!`로 넣는다(애플리케이션의 `schema` 기능에 의존하면 MCP 바이너리를 포함하는 빌드에서 그 기능이 합쳐져 D1에 어긋난다). 스키마의 `$defs` 33개는 schemars 생성기에 넣어 도구 입력 스키마의 루트 `$defs`로 가고, 모든 `$ref`가 그 안에서 풀린다. 1–500 개수와 의미 제한은 설명에 남고(D2), 서버가 모든 명령을 검증한다는 문장도 그대로다. `tools/list` 결과는 26,196바이트에서 57,615바이트가 됐고, 한도 64 KiB(플래너가 정한 증가 경보선이며 client 한도가 아니다)를 시험(`apps/mcp/tests/transaction_commands_schema.rs`)이 지킨다. D4의 대체 경로(열린 스키마와 스키마 도구)는 만들지 않았다. 한도를 넘으면 시험이 실패하고 그때 정한다. 실제 MCP client 검사(`npm run test:mcp`)가 받은 입력 스키마를 strict ajv로 컴파일하고 첫 트랜잭션 인자는 받고 없는 op의 명령은 거절하는지 검사한다. 한계: 인자를 스키마로 먼저 검사하는 client나 JSON Schema 일부만 받는 모델 도구 모드는 잘못된 명령을 서버에 보내기 전에 거절한다(시험하지 않음). 기록: `docs/verification/p82-s4-command-schema.md`의 PR3 절. 다음: PR4(TS 검증기 대조), S3(MCP 리소스), S6(완료 기록).

## P82 S4 PR2: ajv로 명령 corpus 실행 (T2)

`scripts/command-schema-check.mjs`(`npm run test:command-schema`, `npm run check`에서 `test:client` 바로 뒤)가 공유 corpus의 모든 사례를 ajv 8.20.0(JSON Schema 2020-12, strict)으로 `commands.schema.json`에 대조한다. ajv는 정확한 버전의 루트 devDependency가 됐다(MCP SDK로 이미 설치돼 있었다). 기대 판정은 사례의 `schema` 재정의가 있으면 그것, 없으면 serde 판정이다. 스키마가 쓰는 형식 네 개(`double`·`uint`·`uint64`·`int64`)는 값을 검사하지 않는 주석으로 등록하고, 그 밖의 형식은 strict 모드가 거절한다. 명령 목록은 스키마의 루트 `oneOf`에서 읽고(54개), 명령마다 재정의 없는 수락 사례와 거절 사례가 하나씩 있어야 한다. 그래서 사례 72개를 더했고, `reorder` 색인 2^64(스키마는 받고 serde는 거절)를 이유와 함께 하나 더 기록했다(157개, 재정의 16개). 새 사례 가운데 DTO와 스키마가 어긋난 것은 없었다. 단위 시험 `scripts/command-schema-check.test.mjs`(31개, `test:checks`)와 변이 5개. 기록: `docs/verification/p82-s4-command-schema.md`의 PR2 절. 다음: PR3(MCP `commands`에 생성 스키마), PR4(TS 검증기 대조), S3(MCP 리소스), S6(완료 기록).

사용자 결정(2026-12-06): P82 범위 문구 '요약/상세 결과'는 요약 줄과 전체 `structuredContent`로 충족한 것으로 본다(S5의 확인 요청). P41은 문서화한 한계로 닫는다(S1에서 보류한 결정). 둘 다 S6 완료 기록에서 로드맵에 반영한다.

## P82 S4 PR1: 명령 스키마 생성과 serde corpus (T2)

Opus 계획대로 S4를 네 PR로 나눴다. PR1은 `chemifree-application`의 선택 기능 `schema`(schemars derive, API·CLI 빌드에는 없음)로 명령 DTO의 JSON Schema를 만들고 `crates/application/tests/data/command-schema/commands.schema.json`에 고정한다(`CHEMIFREE_BLESS_COMMAND_SCHEMA=1`로 갱신). 공유 corpus(84개)는 serde가 받는지를 진실로 삼아 두 읽기 경로에서 확인한다. 스키마는 serde가 받는 것만 말하고 의미 제한(id 형식, 1–500개 등)은 서버가 `invalid_command`로 알린다. 스키마는 문서화된 객체·문자열 형태만 설명한다. serde가 받지만 문서에 없는 배열·맵 형태(6개)는 서버가 계속 받고, corpus에 "undocumented serde form:" 이유로 표시하며 테스트가 그 외의 '스키마 거절·serde 수락'을 막는다. JSON Schema가 표현 못 하는 정수(5.0, 5e0, -0)와 중복 키도 이유와 함께 표시했다. 기록: `docs/verification/p82-s4-command-schema.md`. 다음: PR2(ajv로 corpus 실행), PR3(MCP), PR4(TS).

## P82 S5: MCP 분석·export 도구 (T2)

Opus 추천으로 S3(요약/상세)보다 먼저 했다. 읽기 전용 도구 9개(`chemifree_chem_validate`·`_aromaticity`·`_identity`·`_substructure`·`_stereo`·`_cip`·`_inchi`·`_properties`, `chemifree_document_export`)를 `apps/mcp/src/analysis.rs`에 더했다. 같은 request_id의 HTTP 응답과 같음을 확인했고, 실행 가능한 연산마다 도구나 `NOT_EXPOSED` 이유(15개)가 없으면 테스트가 실패한다. 앞으로 엔진 PR이 연산을 실행 가능하게 하면 그 PR이 MCP 도구나 이유를 더해야 한다. 큰 결과는 HTTP/CLI처럼 연산별 한도와 전체 응답 전달이며 MCP만의 요약/상세 분리는 만들지 않는다(Opus 추천). 로드맵 범위 문구 '요약/상세 결과'를 요약 줄과 전체 응답으로 충족했다고 볼지는 사용자 확인이 필요하다(P82 완료 기록 전에). 서버 코드는 바뀌지 않았다. 기록: `docs/verification/p82-s5-analysis-export-mcp.md`. 남은 P82 일: 스키마 생성·불일치 검사(S4), MCP 리소스(S3, 행 제목의 '리소스'), 완료 기록(S6).

## P82 S2: MCP 편집·저장 도구 (T2)

`apps/mcp`에 도구 6개(`chemifree_document_create`·`_transaction`·`chemifree_history_undo`·`_redo`·`chemifree_document_save`·`_close`)를 더했다. Opus 추천대로 정한 것: `commands`는 열린 스키마(서버 검증)이고 Rust DTO 스키마 생성·TS 불일치 검사는 S4, `partial`은 적용된 결과라 도구 오류가 아님(S1 규칙 변경), 닫기는 `discard_unsaved`를 보내지 않음. 리뷰 반영: 트랜잭션·undo·redo·저장은 destructive(삭제 가능, undo 기록과 세션을 웹과 공유), 닫기는 idempotent 아님. 편집은 서버가 request_id로 재생하고, 응답을 잃은 편집 오류는 request_id를 알려 같은 서버 프로세스가 도는 동안 다시 묻게 한다(재시작 뒤에는 다시 적용되므로 문서를 읽으라고 말한다). 실제 MCP client 검사는 생성 재생·revision 충돌(양방향)·저장·닫기·API 재시작 뒤 재발견까지 확인한다. 한계: API가 다른 포트로 재시작하면 첫 호출은 이전 주소로 가서 실패하고 다음 호출이 기록을 다시 읽는다. 기록: `docs/verification/p82-s2-edit-save-mcp.md`. 남은 P82 일: 큰 결과 요약/상세(S3), 스키마 생성·불일치 검사(S4), 분석·export 도구(S5), 완료 기록(S6).

## P82 S1: 읽기 전용 로컬 MCP 어댑터 (T2 시작)

T1을 마친 뒤 사용자 요청("opus 추천대로 다음 작업")으로 T2를 시작했다(2026-11-17). `apps/mcp`(`chemifree-mcp`)는 rmcp 기반 stdio MCP 서버이며 실행 중인 `chemifree-api`의 HTTP API만 부른다(Application을 만들지 않고 서버 잠금을 잡지 않음). 서버는 `--server-url` 또는 데이터 디렉터리 `server.lock` 기록(새 `ServerLock::recorded_holder`)으로 찾는다. 도구는 연산 목록·문서 목록·문서 스냅샷과 revision 셋이고, 실제 MCP client 검사 `npm run test:mcp`를 CI 브라우저 job에 붙였다. 새 의존성: rmcp 3.10(Apache-2.0), schemars, hyper client 기능, npm devDependency `@modelcontextprotocol/sdk` 1.32.2. 리뷰 반영으로 서버가 시작마다 새 `instance`를 `server.lock` 기록과 세션 응답에 넣고, 어댑터는 기록으로 찾은 서버의 instance가 다르면 거절한다(낡은 기록이 같은 포트의 다른 데이터 디렉터리 서버로 이어지지 않음). 남은 P82 일: 편집·저장 도구(S2), 큰 결과 요약/상세(S3), Rust DTO 스키마 생성과 TS 검증기 불일치 검사(S4), 분석·export 도구(S5), 완료 기록(S6). 보류한 사용자 결정: P41을 문서화한 한계로 닫을지(Opus 추천: 닫음), 에이전트 편집의 웹 실시간 표시는 P82 밖. 기록: `docs/verification/p82-s1-read-only-mcp.md`.

## P34 완료 기록 (T1)

P34(고리·사용자 템플릿·Et 표시와 attachment 편집)는 문서화한 범위 안에서 끝났다(2026-11-17): P34a–i(#174·#175·#177·#178·#180·#181·#182·#183·#185), S1(#291 사용자 템플릿 파일 검사를 공통 검사로, 병합 addeb460, main CI run 44061022248), S2(#292 오래된 실행 기록 정리). 사용자 결정(A안)으로 "출처가 다른 템플릿을 provider로 분리"는 provider 포트 없이 기본 고리 레시피와 사용자 조각 파일이라는 두 출처로 충족한다고 보았다(범위·수락 문구는 그대로, 원하면 다시 연다). 로드맵 P34는 `done`이고, P34만 후속이던 OPS-01.template-replacement·OPS-01.user-template-files를 `implemented`로 바꿨으며 MODEL-02.rest·MODEL-04.rest·OPS-02.rest에서 P34를 뺐다. 수락 기준별 근거와 한계: `docs/verification/p34-completion.md`. 하지 않은 것: 템플릿 provider 포트·DATA 기반 라이브러리, 약어 사전과 문자→그래프 약어(사용자 문자 조각 표시는 P35p #202), 일반 치환기, 융합·스피로 연결, 배치·충돌 회피. 이 미룬 항목을 맡은 열린 로드맵 행은 없다(치환기는 P77이 가장 가깝다). T1의 행은 모두 끝났다. 다음 트랙의 시작은 사용자 요청이 정한다.

## P34 S1: 사용자 템플릿 파일 검사를 공통 검사로 (T1)

사용자 선택(A안: provider 포트 없이 기본 내장 레시피와 사용자 조각 파일을 출처별 분리로 본다)대로 P34를 provider 포트 없이 닫는 첫 PR이다. 사용자 템플릿 파일의 순수 검사(64 KiB 한도, 엄격한 UTF-8 해독과 빈 파일 거절, BOM 보존, 내려받기 파일명, 교차 결합 저장 거절)를 `apps/web/src/lib/user-template-file.ts`로 동작 변경 없이 옮기고, `scripts/web-user-template-client-check.mjs`(`npm run check`에 포함된 test:client)로 검사한다. 요청 순서·서비스 세대 가드와 실제 내려받기·재선택·삽입 흐름은 여전히 CI 브라우저 스크립트 `test:browser:user-template`만 검사한다. 변이 5개(한도+1, `fatal: false`, `ignoreBOM: false`, 파일명 대체값, 교차 결합 기준)를 모두 잡았다. 남은 P34 일은 납품 기록 PR이다.

## P34 S2: 오래된 실행 기록 정리 (T1)

P34a–i 기록·CONTRACT·README·요구사항 요약·로드맵 P34 메모에 남아 있던 "검사 미실행"·"P34 in_progress" 문구를 병합 PR과 main CI 근거로 바꿨다. 슬라이스 기록 본문과 로드맵 메모의 슬라이스 문장은 작성 세션 기록으로 두고 맨 앞에 병합·CI 한 줄을 붙였다. #201은 P35o(Et 표시 문자 편집)이며 P34i 후속으로만 인용한다. 상태 변경은 없다(P34 `in_progress` 유지). 

## P19 완료 기록 (T1)

P19(분자식·질량·동위원소 분석)는 문서화한 범위(`chem.properties`, `chemifree-properties-1`) 안에서 끝났다(2026-11-17): #81(첫 범위), #288(S1 분자식 수락 기준), #289(S2 표시 경계·프로필 구분, 병합 57540671, main CI run 44030251103). 로드맵 P19는 `done`이고, CHEM-01.rest와 선언 경로 `chem_properties`에서 P19를 뺐다(P19만 후속이던 부분은 없어 상태 변화 없음). CONTRACT의 `chem.properties` 응답 문장에 분자식 표기(Hill 순서, `[13C]`, 전하 접미사)를 적었다. 수락 기준별 근거와 한계: `docs/verification/p19-completion.md`. 하지 않은 것: 개인 질량 등록과의 호환성(로컬 `content_invalid`, 관찰 호환 프로필은 합성 자료로만 검사), 일반 `numeric_precision`(STYLE-01.rest), 불확도 전파. 수락 기준의 "계산 정밀도 설정"은 CONTRACT상 유일한 정밀도 설정인 질량 표시 자릿수로 좁혀 고쳤다(원래 문구는 로드맵 메모에 남기고, 유지하려면 P19를 다시 연다). T1에 남은 행은 P34이며, 시작은 사용자 요청이 정한다.

## P19 S2: 표시 경계·프로필 구분 (T1)

테스트만 더했다(`crates/application/src/operations/property_closure_tests.rs`). NIST 대표 탄소로 표시 자릿수 0·8 경계(`"12"`, `"12.01073590"`), 공개 데이터(NIST)와 관찰 호환 프로필 종류(합성 mass-input 자료로 대신함, 관찰 결과와의 호환성은 미검증)을 함께 등록했을 때 프로필별 답과 id 없는 요청의 `mass_data_ambiguous`, 명시 수소에서 라디칼이 정확 질량을 바꾸지 않음을 확인한다. 정밀도 변경 뒤 저장 파일 불변은 기존 `settings.rs` 테스트가 바이트로 확인한다. 근거와 변이: `docs/verification/p19-s2-display-profiles.md`. 남은 P19 일은 S3 기록 PR이다.

## P19 S1: 분자식 수락 기준 검사 (T1)

테스트만 더했다(`crates/application/tests/properties_acceptance.rs`). `chem.properties` 분자식을 `Application::execute`로 불러 염(나트륨 아세테이트의 분자·성분 범위와 전하), 라디칼(이중항·일중항·삼중항의 수소 감소, 전하 라디칼은 `hydrogens_unavailable`로 거절), 명시·추론 수소, 동위원소 표기, Hill 순서(탄소가 없으면 알파벳순이라 질소 이중항은 `H2N`)를 확인한다. 변이 4개 근거는 `docs/verification/p19-s1-formula-acceptance.md`. P19 마감 계획: S2 표시 자릿수 0·8 경계, 공개 데이터와 관찰 호환 프로필 구분, 정밀도 변경 뒤 저장 문서 불변을 크레이트 내부 테스트로, S3 기록 PR로 `done`(질량 쪽 동위원소·전하는 `crates/application/src/operations/property_tests.rs`가 이미 검사하고, `[13C]`·전하 접미사 표기는 S3에서 기록한다). 개인 질량 등록 호환성(로컬 `content_invalid`)은 한계로 남긴다.

## P17 완료 기록 (T1)

P17(고리 인식과 방향족·Kekulé 변환)은 문서화한 범위(`chemifree-aromaticity-2`) 안에서 끝났다(2026-11-17): #82(검사·변환), #284(S1 코퍼스 재번호·표기 불변성), #285(S2 공개 사례와 작은 보강, 병합 5fb36cd6, main CI run 43977176414). 로드맵 P17은 `done`이고, P17만 후속이던 제한된 부분 MODEL-02.4·MODEL-02.5·CHEM-02.1·CHEM-02.2는 `implemented`로 바꿨다. MODEL-02.rest·CHEM-02.rest·LAYOUT-03.rest와 선언 경로 `chem_graph`에서는 P17을 뺐다. 수락 기준별 근거와 한계: `docs/verification/p17-completion.md`. 하지 않은 것: 4n+2 고리·융합 블록의 인접 donor 판정, Kekulé 변환의 질소 수소 리셋(이슈 #249, 파일 형식 변경 없이 한계로 둠), 500개 명령을 넘는 변환. 남은 화학 범위는 로드맵 `tracks.on_demand` 메모가 맡고 뒤 트랙이 필요로 할 때 다시 연다. T1에 남은 행은 P19·P34이며, 시작은 사용자 요청이 정한다.

## P17 S2: 공개 사례와 작은 보강 (T1)

conformance 사례 2개를 더했다: 전하 고리(피리디늄) 방향족·Kekulé 왕복, 인접 donor(1,2-dihydro-1,2-diazete) 거절 시 리비전·결합·undo 불변. `calculate`의 확인 없는 조회는 `invalid_graph`로 멈추고(CONTRACT "Limits"), `restricted_target` 값은 새 테스트가 고정한다. 동작 변화는 잘못된 그래프에서 패닉 대신 거절하는 것뿐이다. conformance 123개. 근거와 변이(C1은 자동 권한 검사가 거절해 실행하지 않음)는 `docs/verification/p17-s2-hardening.md`. 남은 P17 일은 S3 기록 PR이다.

## P17 S1: 코퍼스 재번호·표기 불변성 (T1)

테스트만 더했다(`crates/providers/tests/aromaticity_corpus_invariance.rs`). 방향족 코퍼스 196개 기록을 두 가지 고정 재번호로 다시 만들어 고리계·분류·이유·전자 수·변환 결과·화학 identity가 같음을 확인하고, Kekulé·방향족 표기 80쌍 중 74쌍이 일치함을 확인한다. 나머지 6쌍(azulene, biphenylene, heptalene, cyclotriazane, trioxadithiolane, CH2 고리에 붙은 triazane)은 표기에 따라 거절 이유가 달라 결과를 표로 고정했고, CONTRACT의 "한 분자의 두 표기는 분류가 같다" 문장을 이 차이를 적도록 고쳤다. 화학 모델은 바꾸지 않았다. 변이 M1–M5 근거는 `docs/verification/p17-s1-corpus-invariance.md`. P17 마감 계획(Opus): S2 공개 conformance 사례(전하 고리 왕복, adjacent_donors 거절 시 문서 불변)와 `calculate`의 확인 없는 인덱싱 정리·`restricted_target` 고정 테스트, S3 기록 PR로 `done`. 이슈 #249의 질소 수소 리셋은 파일 형식 변경 없이 한계로 남긴다(CONTRACT가 Kekulé → 방향족 → Kekulé 왕복을 정확히 유지하려고 일부러 정한 동작이다).

## P48 완료 기록 (T1)

P48(파일·텍스트 가져오기/내보내기 전체 UX)은 문서화한 범위 안에서 끝났다(2026-11-17): #277(S1 SMILES 배치), #279(S2 좌표 없는 MOL/SDF 배치), #280(S3 Import 카드), #281(S4 겹침 보고), #282(S5 Export 카드, 병합 5ecb1975, main CI run 43937571536). 로드맵 P48은 `done`이고, traceability 후속 6곳(CODEC-01/02/03/05/06.rest, OPS-02.rest)에서 P48을 뺐다. 수락 기준 항목별 근거는 `docs/verification/p48-s5-export-card.md`에 있다. 하지 않은 것: CDXML·CDX 좌표 없는 배치(위치 없는 노드는 `missing_position`으로 거절), 입체 성분 배치(격자와 `layout_not_covered`), 요청 자체의 취소 신호. T1에 남은 행은 P17·P19·P34이며, 시작은 사용자 요청이 정한다.

## P48 S5: 웹 Export 카드 하나 (T1, P48 마지막 조각)

사용자 상시 지시(Opus 추천대로 진행)에 따라 Opus가 P48을 S5로 닫기로 했다: P48 범위에 "내보내기 통합"이 들어 있다. 사양은 Opus가 정했고(E1–E26) 기준 문서는 CONTRACT client policy "Web Export card (P48 S5; no service change)"다. Lead question Q1은 P87(#271)·P42(#276) 선례대로 정했다: 이 PR은 P48을 `in_progress`로 두고, 병합 뒤 별도 기록 PR이 `done`으로 바꾸며 traceability 후속 6곳에서 P48을 뺀다.

- 화면: `apps/web/src/components/export-card.tsx`(열린 문서에만). **Export format** 선택(SMILES, MOL, SDF, CDXML, CDX, SVG picture), 기본값 없음, 문서가 열린 동안만 기억. 네 내보내기 패널은 같은 파일 안의 `SmilesExportFlow`·`CtExportFlow`·`InterchangeExportFlow`·`SvgExportFlow`로 옮겼고 형식별 key로 다시 띄운다. 요청·바이트·손실·동의·다운로드 재확인은 그대로다. MOL 버전과 SMILES 형식은 형식을 바꿔도 유지된다. 파일 이름은 `chemifree.<format>`(`apps/web/src/lib/export-formats.ts`)이고 Import 카드가 MOL·SDF·CDXML·CDX를 같은 형식으로 읽는다. SVG는 내보내기 전용이다.
- 카드 밖: 그래프 Copy/Cut/Paste, 장면 클립보드, 템플릿 다운로드, 저장, InChI. 빈 화면에는 Export 카드가 없다.
- 검사: 새 client check `web-export-formats-client-check.mjs`, 새 smoke 단계 "Export card"(`scripts/lib/export-card-smoke.mjs`·`export-card-reopen-smoke.mjs`, 결과 키 13개: 형식 전환·취소·이력 유지, MOL·SDF·CDXML·CDX 파일을 저장 경로에서 Import 카드로 다시 열기, SMILES 텍스트 다시 가져오기, 손상 파일 거절, SVG는 가져오지 않음, 빈 화면). 기존 내보내기 검사(smiles·mol·cdxml clipboard, compute-stop, smoke 9단계)는 locator만 카드로 옮겼다. 기록: `docs/verification/p48-s5-export-card.md`.
- CDXML·CDX 좌표 없는 배치는 하지 않는다: CDXML과 CDX는 자기 좌표를 가지며, 위치 없는 노드는 `missing_position`으로 거절한다(interchange_projection.rs). 필요해지면 이슈로 연다.
- P48 완료 근거(수락 기준 항목별)는 검증 기록의 표에 있다. 가져오기·내보내기 요청 자체에는 취소 신호가 없고, 취소는 형식 전환·Clear로 결과를 버리는 것과 서비스 시간 제한 중단이다.

## P48 S4: 생성 배치 겹침 보고 (T1)

사용자 결정(2026-11-16): Opus 추천대로 기준 0.3b, 보고만(동의 없음), 생성한 원자만 본다. 사양은 Opus가 정했고(V1–V31, Lead questions 없음) 기준 문서는 CONTRACT "Layout of imported components (P48 S1)"의 **Overlaps (P48 S4)**와 "Layout of coordinate-free records (P48 S2)"다.

- 규칙: P42 엔진이 배치한 성분 안에서 결합 없는 원자 쌍의 거리가 0.3b보다 작으면(엄격한 `<`) 성분마다 `generated_layout_overlap` 손실 하나(`atoms[...]`, MOL은 `records[N].atoms[...]`, normalized/geometry, 동의 불필요). 사유에 정확한 쌍 수와 앞의 20쌍. 좌표는 바꾸지 않는다. 격자·한 점 성분, 성분 사이, 기존 원자는 보지 않는다(포장 간격 2b와 60 pt 시작점, b ≤ 200이라 겹칠 수 없음). P42의 `layout_overlap`(0.5b, 경고)과 달리 손실이다: 성공 응답의 진단은 웹 SMILES 클립보드 확인이 거절하고, 손실은 다이제스트·재전송·손실 목록에 이미 들어간다.
- 동의: SMILES는 그대로 `accept_loss` 없이 커밋된다. MOL은 `generated_layout` 때문에 이미 `accept_loss`가 필요해 결과가 같다. 사양 V19의 "MOL 거절 `details.losses`에도 나온다"는 오늘 MOL 거절이 `{record}`만 싣는 것과 맞지 않아 SMILES·내보내기에만 해당하는 것으로 좁혔다(MOL 거절의 손실 목록은 범위 밖).
- R1 다이제스트 `0x54bee8918bc4a96c`는 그대로이고 다시 기록하지 않았다(겹치는 조각 없음).
- 검사: `import_layout/tests.rs`(단위), `crates/application/tests/import_layout_overlap.rs`(10: TTBM 4쌍, TNPM으로 0.3b와 0.5b 구분, 성분 순서, 격자·한 점 제외, MOL 경로·재전송·SMILES와 비트 동일), conformance `smiles-import-layout-overlap`(121건). 가드 변이(기준 0.5, `<=`, 결합 검사 제거, 격자 검사, 0 기준 번호, 동의 필요, MOL 호출 제거, 상한 20) 모두 잡힘.

## P48 S3: 웹 Import 카드 하나 (T1)

사용자 결정(2026-11-16): Opus 추천 화면 구성(자동 판별 + 수동 변경, CDXML/CDX는 지금처럼 새 문서)대로 진행한다. 사양은 Opus가 정했고(I1–I25) 기준 문서는 CONTRACT의 client policy "Web Import card (P48 S3; no service change)"다. 사양의 Lead questions Q1–Q4는 상시 지시에 따라 리드가 Opus 추천대로 정했다: 고르거나 놓은 CDXML/CDX 파일도 **Read … pages and molecules**를 눌러야 보내고, 붙여넣은 SDF는 기존 파일 경로(같은 연산)로 보내며, 가져온 뒤 원본을 지우는 규칙은 형식별로 오늘 그대로 두고, 사용자가 고른 형식은 타이핑해도 유지한다(새 파일·클립보드 읽기·Clear·빈 텍스트에서 초기화).

- 화면: `apps/web/src/components/import-card.tsx`(빈 화면과 열린 문서의 MOL/SDF 패널 앞). SMILES·MOL/SDF·CDXML 패널의 가져오기 부분은 같은 파일 안의 `SmilesImportFlow`·`CtImportFlow`·`MolTextImportFlow`·`InterchangeImportFlow`로 옮겨 카드가 띄운다. 내보내기 부분은 그대로다. 서비스·리더·손실·동의 변경은 없다.
- 판별: `apps/web/src/lib/import-detect.ts`. 확장자 먼저, 다음 내용(CDX 서명 → `<CDXML` → `$$$$` → `M  END`/counts → SMILES 문자(약함)). 확장자와 강한 내용이 다르면 애매함이고, 애매하면 아무것도 보내지 않는다. 텍스트는 CDX가 될 수 없다. 200 KiB 넘는 파일은 읽기 전에 거절하고, 형식별 한도·디코딩은 그대로다.
- 빈 화면: SMILES·MOL·SDF도 판별하지만 "열린 문서가 필요" 안내만 보이고 보내지 않는다. 미해결 SMILES·MOL 가져오기는 형식을 바꿔도 카드에 남는다.
- 검사: 새 client check `web-import-detect-client-check.mjs`·`web-import-decode-client-check.mjs`, 새 smoke 단계 "Import card"(`scripts/lib/import-card-smoke.mjs`, 결과 키 `import_*` 9개, `editor-import-card.png`). 기존 SMILES·MOL·CDXML 브라우저 검사와 smoke 단계는 locator만 카드로 옮겼고 결과 키·단언은 그대로다. 변이와 리뷰 처리: `docs/verification/p48-s3-import-card.md`.
- 리뷰 중 판단: 열린 문서에서 불확실한 CDXML 생성 시도를 지운 뒤 미리보기가 남는다는 지적은 재현되지 않았다. 지우기 버튼은 서비스 재시작이 감지된 뒤에만 나오고, 재시작은 세대를 바꿔 옛 미리보기를 숨긴다(`cdxml-import.tsx`의 `prepared.generation` 비교). 이를 확인하는 단언을 `web-cdxml-import-check.mjs`에 더했다.
- 후속 없음: 내보내기 UI는 S5, 겹침 보고는 S4에서 처리. CDXML·CDX 좌표 없는 배치는 하지 않는다(S5 참고).

## P48 S2: 좌표 없는 MOL/SDF 배치 (T1)

사용자 결정(2026-11-16): Opus 추천대로 헤더 2행 21–22바이트가 `2D`이고 모든 좌표가 0인 레코드만 배치하고 손실을 보고한다. 사양은 Opus가 정했고 기준 문서는 CONTRACT "Layout of coordinate-free records (P48 S2)"다. 사양의 열린 질문 Q1–Q4는 사용자의 상시 지시(결정이 필요하면 Opus에게 묻고 진행)에 따라 리드가 Opus 추천대로 정했다: 결합 표시가 있는 성분은 엔진에 넘기지 않고 원본의 한 점(0,0)으로 두어 한 점으로 쌓고, 0,0의 원자 하나도 배치하며, MOL의 "모든 손실은 `accept_loss`" 규칙은 그대로 두고, 표시 없는 이중결합의 생성 기하는 S1처럼 받아들인다.

- 범위: 선택한 레코드만 검사한다. 그 밖의 레코드(3D, 0이 아닌 좌표 하나라도, 다른 차원 코드)는 오늘과 같은 명령·좌표·손실이다. Chemifree가 쓴 MOL은 헤더 2행이 비어 있어 해당하지 않는다.
- 배치: S1과 같은 원점·결합 길이·성분 분할·임시 문서·쌓기·격자 대체(`operations/import_layout.rs`로 공통화, `molfile_layout.rs` 새로). SMILES는 비트 단위로 그대로다(`smiles_import_layout_digest.rs` 통과). 같은 그래프면 MOL과 SMILES 좌표가 비트 단위로 같다.
- 손실: `generated_layout`(`records[N].atoms`)과 성분마다 `layout_not_covered`(표시 있는 성분은 "원본 좌표의 한 점"), 순서는 판독기·미선택 레코드 손실 다음, 투영 손실 앞. 재전송도 같다.
- 검사: `crates/application/tests/molfile_import_layout.rs`(9), `molfile_import_layout_guards.rs`(8: 3D 전부 0, x 하나·z 하나 0 아님, 헤더 변형, 원자 없음, 원자 하나, 표시 성분, V3000 collection). 가드 변이 9개 모두 잡힘.

## P48 S1: SMILES 가져오기 배치 (T1)

사용자 결정(2026-11-16): Opus 추천대로 P48 첫 조각으로 좌표 없는 SMILES 가져오기에 P42 배치를 쓴다. 사양은 Opus가 정했고, 기준 문서는 CONTRACT "Layout of imported components (P48 S1)"이다. Opus 추천(Q1–Q4)대로 응답에 배치 모델 필드를 더하지 않고(손실 사유에 이름이 있다), 사면체 중심만 있는 성분도 격자에 두며, 겹침은 보고하지 않고, 간격 2b·줄 폭 20b로 한다.

- 범위: 읽은 그래프의 연결 성분마다(`.`을 건너는 고리 닫힘은 한 성분) P42가 통째로 받아들이면 그 좌표를, 거절하면(융합·다리·스피로·13원자 이상, 입체 정보 `stereo_in_layout`) 그 성분만 오늘의 격자(10열, 30pt)에 둔다. 임시 문서에서 P42를 돌리므로 P42 규칙은 그대로다.
- 손실: `generated_layout` 하나(문구 갱신)와 격자 성분마다 `layout_not_covered`(`atoms[i, ...]`, 모델·거절 코드, 동의 불필요). 재전송도 같은 보고. 다이제스트·`model_id`(`chemifree-smiles-1`)는 그대로다.
- 배치: 성분 상자를 (X0, Y0)부터 간격 2b로 늘어놓고, 20b를 넘으면 다음 줄. 단일 성분이 격자로 떨어지면 오늘과 같은 좌표다.
- 코드: `crates/application/src/operations/smiles_layout.rs`(새), `smiles.rs`. 검사: `crates/application/tests/smiles_import_layout.rs`, `smiles_import_layout_fallback.rs`, `smiles_stereo_import.rs` 갱신, 웹 모의 좌표(`web-smiles-clipboard-check.mjs`).
- 납품: #277(병합 `d7ea7da5`, main CI 성공).
- 정리(#278, 동작 불변): 격자 경로 하나로 합침, 그래프 명령 생성기 공유, 격자 상수를 `smiles_layout.rs`로, 성분마다 그 성분만 담은 임시 문서에서 배치. `smiles_import_layout_equivalence.rs`(합쳐 가져온 성분과 따로 가져온 성분의 모양이 같다, 1e-9)는 main 코드와 이 코드 모두에서 통과하고, main과의 비트 단위 동일성은 main(`d7ea7da5`)에서 기록한 다이제스트 `smiles_import_layout_digest.rs`가 보인다(다시 기록하려면 세 생산 파일을 main 것으로 되돌린 복사본에서 실행해 출력된 값을 쓴다), 방향족 변환과 배치 적용이 계산 전 잠금(`copy_for_compute`)과 잠금 아래 커밋(`commit_computed`)을 공유한다. 진단을 담는 재전송 기록(#273 후속)은 아직이다.
- 남은 것(P48): 입체 성분 배치는 격자로 남긴다(MOL은 S2, 가져오기 UI는 S3, 겹침 보고는 S4, 내보내기 UI는 S5에서 처리).

## P42 S4: 배치 웹 UI (T1)

사용자 결정(2026-11-15): Opus 추천대로 P42 마지막 조각으로 `layout.structure` 웹 UI를 만든다. 사양은 Opus가 정했다(규칙 W1–W33). Opus 추천(Q1–Q3)대로 이 조각으로 P42를 문서화된 범위 안에서 `done`으로 두고(LAYOUT-01~03은 `partial`, 후속 P43/P44), 빈 선택은 "전체 배치"로 해석하지 않으며, 적용 실패·중단은 페이지 알림에, 미리보기 거절·중단은 패널에 보인다.

- 패널 "Chain and ring layout": 활성 배치의 원자·결합 선택을 보낸다(`objects: []`, `instance`·`scope` 항상, `time_limit_ms` 없음). 스위치 "Move only the selected atoms"가 `scope: "selection"`. 버튼 Preview layout / Apply layout / Clear preview.
- 미리보기: 개수·고리·겹침 경고, 거절은 이유 문장·원자·한도, 중단은 compute-stop 알림. 캔버스에 점선 겹침 표시(`data-editor-overlay`, 내보내기 제외). 같은 서비스 프로세스·같은 내용·같은 revision·같은 요청일 때만 현재이고, 아니면 "out of date"로 표시하고 겹침을 숨긴다(렌더 중 계산, effect 없음).
- 적용: `editor.mutate`로 미리본 요청을 `expected_revision`과 함께 보낸다(한 번의 실행 취소 단위). `layout_unchanged`면 revision 그대로, 편집이면 +1인지 클라이언트가 검사한다.
- 코드: `apps/web/src/lib/document-contract/layout.ts`, `hooks/use-layout-preview.ts`, `components/layout-panel.tsx`, `lib/layout-refusals.ts`, `editor/layout-ghost.ts`, `editor/layout-ghost-layer.tsx`. 검사: `scripts/web-layout-client-check.mjs`(test:client), `web-compute-stop-check.mjs`의 배치 단계, 브라우저 스모크 결과 키 6개(`layout_*`).
- 납품: #275(병합 `e17d7b9e`, main CI 성공). P42는 #272–#275로 문서화된 범위 안에서 `done`이다.
- 남은 것: 융합·스피로·다리·거대 고리(P43/P44), 템플릿, 점수, 충돌 해결, 실행 취소 라벨, 미리보기 위치로 화면 이동. #273·#274 리뷰의 후속 리팩터는 아직이다. 샌드박스 러너는 `apps/web/node_modules`를 바인드하지 않아 그 안에서는 `npm run lint`가 `@eslint/js`를 못 찾는다(러너 밖에서는 통과).

## P42 S3: 단순 고리 배치 (T1)

사용자 결정(2026-11-15): Opus 추천대로 P42 세 번째 조각으로 단순 고리를 배치한다. 사양은 Opus가 정했다(규칙 R1–R27, CONTRACT "Chain and simple ring layout"). 당시 P42는 웹 UI 조각까지 `in_progress`로 두었다(S4에서 `done`).

- 범위: 배치 집합에 온전히 들고, 단일 고리(cycle rank 1)이며 다른 고리계와 원자를 공유하지 않는 3~12원자 고리. 문서 결합 길이의 정다각형으로 놓는다. 방향족 결합은 모양에 영향이 없다.
- 거절: 기존 `ring_in_layout_set`을 넷으로 나눴다(이 순서로 검사): `ring_partly_in_layout_set`, `fused_ring_in_layout_set`(융합·다리), `spiro_ring_in_layout_set`, `large_ring_in_layout_set`(`limit: 12`). 고정 고리계는 전처럼 움직이지 않는다.
- 배치: 고리는 사슬 트리의 한 단위다. 부모에서 들어온 고리는 부모 결합을 곧게 잇고, 치환기는 바깥 이등분선으로, 한 원자에 둘 이상이면 바깥 각을 고르게 나눈다(육각형에 둘이면 ±40°). 자유 고리는 첫 원자를 오른쪽 끝에 두고 시계 방향으로 돈다(편집기 고리 템플릿과 같아 갓 넣은 5·6원자 고리는 그대로다). 도는 방향과 시작 원자는 고리 정규 코드로 정하고, 동점이면 작은 id. 고리 없는 그림은 S1과 비트 단위로 같다.
- 응답: `components[].rings`(`chains`와 같은 모양) 추가, model `chemifree-chain-layout-2`. 적용(S2)은 그대로다. 케쿨레 벤젠 템플릿은 거울상으로 나와 네 원자가 자리를 바꾸므로 적용하면 움직인다(방향족 벤젠은 그대로).
- 남은 것: 융합·스피로·다리·거대 고리(P43/P44), 템플릿, 점수, 충돌 해결(웹 UI는 S4). #273 리뷰의 후속 리팩터 둘(계산 후 커밋 공용 도우미, 진단을 담는 재전송 기록)은 아직이다.

## P42 S2: 사슬 배치 적용 (T1)

사용자 결정(2026-11-15): Opus 추천대로 P42 두 번째 조각으로 미리보기를 편집으로 적용한다. 사양은 Opus가 정했다(규칙 A1–A48, CONTRACT "Chain layout preview and apply").

- 연산: 새 연산 없이 `layout.structure`에 `mode: "apply"`(카탈로그 40개 유지). `expected_revision` 필수, `selection_before`/`selection_after` 선택. 미리보기에서 이 셋을 보내면 `invalid_request`.
- 편집: 미리보기와 같은 준비·배치로 계산한 뒤, 위치가 바뀐 원자마다 `MoveAtoms` 하나(원자 오름차순, instance 명시)를 한 트랜잭션으로 커밋한다. 배치 집합 500원자 상한이라 명령 500개 상한을 넘지 않는다(컴파일 시 단언). 아무것도 움직이지 않으면 `ok`와 `layout_unchanged`, 새 revision·이력 없음.
- 응답: 보통의 문서 응답(미리보기 결과 필드 없음). 겹침은 적용한 뒤 `layout_overlap` 경고. 실행 취소/다시 실행은 위치를 비트 단위로 되돌린다.
- 계산: `chem.aromaticity_convert`처럼 계산 슬롯을 쓰고(미리보기는 여전히 안 씀), 잠금 밖에서 계산하고, 커밋 때 revision과 시간 제한·취소를 다시 확인한다. 멈춤의 `document_revision`은 null. 같은 request_id 재전송은 진단까지 원래 응답 그대로(`DocumentResponse`의 직렬화하지 않는 진단 필드).
- 웹 클라이언트는 아직 이 연산을 부르지 않는다.
- 남은 것: 웹 UI(미리보기 표시와 적용), 템플릿, 점수, 충돌 해결. 단순 고리는 S3(위)에서 했다.

## P42 S1: 사슬 배치 미리보기 (T1)

사용자 결정(2026-11-14): P42 첫 조각, 결과는 읽기 전용 미리보기(문서 불변, 편집 적용은 다음 조각), P41은 `in_progress`로 두고 현 범위를 선행 조건으로 삼는다.

- 연산: 예약돼 있던 `layout.structure`를 `mode: "preview"`로 실행 가능하게 했다(카탈로그 40개 유지, model `chemifree-chain-layout-1`). 도메인 `crates/domain/src/layout.rs`(준비: 배치/고정 집합, 경계, 구성요소, 거절)와 `layout/chain.rs`(비고리 사슬 좌표), 응용 `operations/layout.rs`. 시간 제한·취소는 있고 계산 슬롯은 쓰지 않는다.
- 규칙: 결합 길이는 문서 설정 `bond_length_pt`, 120° 지그재그, 가지 순서는 (높이, 크기, 정규 코드, id), 고정 원자는 움직이지 않는다. 고정 부분에 붙은 구성요소는 부착점 위치 순서로 놓는다(리드 결정: id 순서는 재번호 불변을 깨므로). id로 동점을 깨는 경우(동형 형제, 같은 코드의 자유 루트 끝, 한 부착점의 동형 구성요소, 위치가 같은 서로 다른 고정 원자)는 좌표 집합만 같고 원자 대응은 자기동형만큼 바뀔 수 있다(CONTRACT "Chain layout preview"). 미리보기는 입력의 방향·쪽을 보존하지 않는다.
- 거절: 고리 원자, 입체 기록, 표시(약어·조각), 부착 결합 둘 이상, 겹친 고정 이웃, 좌표 범위 초과, 객체 선택은 `layout_unsupported`; 빈 선택·모르는 id는 `invalid_request`; 500 원자 초과는 `resource_limit`.
- 남은 것: 고리·템플릿·점수·충돌 탐색, 편집으로 적용, 웹 UI.

## P87 S3: 로컬 제품 실행 (T1, P87 마지막 조각)

- npm 스크립트(`package.json`): `build:product`는 `npm run build:web`(출력 `apps/web/dist`) 뒤 `cargo build --release --locked`로 `chemifree-api`와 `chemifree`(CLI)를 만든다. `start`는 `cargo run --release --locked --quiet --package chemifree-api -- --web-dir apps/web/dist`이며 `--` 뒤 인자를 그대로 넘긴다(`npm start -- --port 8080`). `cargo run`은 `build:product`의 바이너리를 재사용하고, 소스가 바뀌었으면 다시 빌드한다. Vite는 띄우지 않는다. `test:product`는 `node scripts/product-server-check.mjs`이며 `check` 체인에는 넣지 않는다(`check` 잡에는 Chromium이 없다).
- 웹 앱 변경 없음: 웹은 상대 경로 `/api/v1/...`만 쓰고 API base 설정이 없으며, 기본 base `/`와 기본 출력 경로를 그대로 둔다. Vite 개발 프록시(`/api` → 127.0.0.1:3001)도 그대로다. 같은 출처 쓰기는 S1의 `--web-dir` 자기 루프백 출처 허용으로 충족된다.
- `scripts/product-server-check.mjs`는 빌드하지 않는다. `--profile release|debug`(기본 release)로 `cargo metadata`의 target 디렉터리에서 두 바이너리와 `apps/web/dist/index.html`을 찾고, 없으면 `npm run build:product`(debug는 `cargo build --locked --package chemifree-api --package chemifree-cli && npm run build:web`)를 안내하며 종료 1. 임시 디렉터리의 데이터로 일곱 점검을 순서대로 돌린다. 점검마다 `ok <이름>`을 출력하고, 첫 실패는 `FAILED <이름>: <메시지>` 뒤 종료 1이며, 자식 프로세스·브라우저·임시 디렉터리를 모든 경로에서 정리한다.
  - `headers`: `/`(`no-cache`), `/assets/*.js`(1년 `immutable`), 보안 헤더 전부(CSP·nosniff·Referrer-Policy·COOP), `/api/v1/health`의 CSP.
  - `ui-save`: Playwright chromium으로 새 문서를 만들어 원자 2개와 결합 1개를 그리고 저장(`Saved`)한다. 콘솔 오류와 CSP 위반이 없어야 한다.
  - `cli-read`: `chemifree documents show <id> --json`이 같은 데이터 디렉터리의 저장본을 읽는다.
  - `second-server`: 같은 데이터 디렉터리의 두 번째 서버는 종료 4.
  - `port-conflict`: 이미 쓰이는 포트로 시작하면 종료 3.
  - `sigkill-restart`: SIGKILL 뒤 같은 데이터 디렉터리로 다시 시작되고 문서가 목록에 남는다(잠금이 낡지 않음).
  - `sigterm-recovery`: 저장 안 된 편집이 있는 서버를 SIGTERM으로 끝내면 종료 0이고 `drafts/<id>.json`이 남는다. 다음 시작은 목록에 "Unsaved work found"를 보여 주고, 열면 복구 안내가 `recoverable` 상태다.
- CI(`browser` 잡): "Autosave process ownership and explicit restart reconciliation" 뒤, "Browser smoke" 앞에 두 단계를 둔다. `npm run build:web && cargo build --locked --package chemifree-api --package chemifree-cli`, 그다음 `npm run test:product -- --profile debug`. 앞 단계(`web-abbreviation-check`)가 이미 컴파일한 debug 크레이트를 증분으로 쓴다. release 컴파일은 CI에 넣지 않는다(이 잡에는 Rust 캐시가 없어 몇 분이 더 든다). release 경로는 로컬 실행으로 기록한다(`docs/verification/p87-product-server.md`).
- README: `## Run as a local product`를 `## Run locally`와 `## Check and build` 사이에 둔다. 도구 버전, `npm ci`, `npm run build:product`, `npm start`(기본 http://127.0.0.1:3001), 플래그·환경 변수(`--port`, `--data-dir`/`CHEMIFREE_DATA_DIR`, `--compute-concurrency`/`CHEMIFREE_COMPUTE_CONCURRENCY`, `--web-dir`/`CHEMIFREE_WEB_DIR`), 데이터 디렉터리당 서버 하나, 종료 코드(CONTRACT "Local server lifecycle"), 업그레이드 절차(서버 중지 → `git pull` → `npm ci` → `npm run build:product` → `npm start`).
- 추적표 `API-01.6`(implemented, `docs/traceability/requirements.json`): 구현은 `apps/api/src/main.rs`, `apps/api/src/lib.rs`, `crates/providers/src/server_lock.rs`이고, 증거는 `check:check:rust`(`apps/api/tests/static_assets.rs`, `server_lifecycle.rs`)다. `test:product`는 `check`에 닿지 않아 증거가 될 수 없다. implemented 행은 후속을 둘 수 없어 후속은 비웠다. 스크립트(`package.json`, `product-server-check.mjs`)는 `check`에 닿지 않아 구현 목록에서 뺐고 CI 브라우저 잡이 확인한다.
- 남은 것: 단일 실행 파일 P88, 설치 프로그램 없음, Windows·macOS 미검증. P87은 `done`이다(#268·#269·#270, 병합 `7466befa`, main CI 통과). API-01.rest·QUALITY-01.rest 후속 목록에서 P87을 뺐다. T1의 다음 작업은 사용자 요청이 정하며, 트랙에 적힌 행은 실행 순서가 아니고 `depends_on`이 시작 가능 여부를 정한다.

## P87 S2: 로컬 서버 수명 주기 (T1)

- `--compute-concurrency <n>`/`CHEMIFREE_COMPUTE_CONCURRENCY`(1–64, 서버만). 이미 있던 `Application::with_compute_concurrency`에 넘기고, 없으면 기본값(코어 수와 4 중 작은 값)을 그대로 둔다. 범위 밖·정수 아님·빈 값은 clap 사용 오류(종료 2)로 데이터 디렉터리를 건드리기 전에 거부.
- 포트 충돌은 한 줄 안내와 종료 3, `--port 0` 허용(시작 줄에 실제 포트).
- 데이터 디렉터리당 서버 하나: `crates/providers/src/server_lock.rs`의 `ServerLock`(host가 다시 내보냄)이 `<data>/server.lock`에 std `File::try_lock`(저장 잠금과 같은 OS 권고 잠금)을 건다. 두 번째 서버는 기록된 pid·URL을 한 줄로 알리고 종료 4. SIGKILL 뒤에도 다음 시작을 막지 않으며, 파일은 지우지 않는다(지우면 두 서버가 다른 파일을 잠글 수 있음). 잠금은 정리(prune)·서비스 전, 해제는 마지막 초안 쓰기 뒤. 데이터 디렉터리가 없으면 시작 때 만든다. 읽기 전용 데이터 디렉터리(리뷰 반영): 기존 `server.lock`은 읽기 전용 핸들로 잠그고, 없으면 잠금 없이 경고 한 줄과 함께 시작한다(보기 유지, 쓰기는 `read_only`). 기록 쓰기 실패는 시작을 막지 않는다. 기록 URL은 `http://127.0.0.1:`+숫자 1–5개만 보인다. 시험 도우미와 `SELECTION_ENV`는 `apps/api/tests/common/mod.rs`로 모았다.
- 종료 코드 표(0·1·2·3·4)는 CONTRACT "Local server lifecycle". 종료 1 오류는 이제 Display 형식 `Error: <메시지>`(S1 리뷰에서 미룬 따옴표 출력 해결).
- 시험: `apps/api/tests/server_lifecycle.rs`(실제 바이너리), 잠금·포트 충돌·범위 검사 변이를 잡는다. `contract-smoke.mjs`의 요청 로그 서버는 자기 데이터 디렉터리를 쓴다.
- 확인 한계(Opus 결정 C): `--compute-concurrency`가 `Application::with_compute_concurrency`로 넘어가는 연결은 코드 읽기로만 확인했다. 파싱과 범위(1–64)는 시험하지만, main.rs의 호출을 지워도 잡는 시험은 없다(한도가 밖에서 보이지 않음). 관측 가능한 한도(capabilities의 읽기 전용 필드)는 넣지 않기로 했다(사용자 결정 2026-11-14, Opus 추천: 한 번 낸 v1 필드는 유지해야 하므로 시험 하나를 위해 넣지 않음).
- 남은 것: Windows에서 `LockFileEx`는 강제 잠금이라 두 번째 서버가 기록을 못 읽어 "pid unknown"이 될 수 있다(미검증). S3는 완료(위 `## P87 S3` 참조).

## P87 S1: API가 빌드된 웹 앱을 같은 출처로 제공 (T1 시작)

사용자 결정(2026-11-13): 웹 자산은 디렉터리에서 제공(`--web-dir`, 단일 실행 파일은 P88), 데이터 디렉터리당 서버 하나(`<data>/server.lock`, S2), 설정은 플래그와 환경 변수만, 기본 포트 3001 유지.

- 구현: `chemifree-api --web-dir <dir>`/`CHEMIFREE_WEB_DIR`. `/`·`/index.html`은 `no-cache`, `/assets/*` 파일 응답(200·304)은 1년 `immutable`, 나머지 파일과 404는 `no-cache`. 파일 없는 경로는 404(인덱스로 돌리지 않음), 디렉터리 밖 경로 404, `/api`·`/api/`·모르는 `/api/...`는 JSON `not_found` 유지. 모든 응답에 CSP·nosniff·`Referrer-Policy: no-referrer`·COOP. 웹 디렉터리가 없거나 `index.html`이 없으면 데이터 디렉터리를 건드리기 전에 시작 실패(종료 1). `--web-dir`이고 `--allow-origin`이 없으면 자기 루프백 출처만 허용(Vite 5173/4173 제외).
- 의존성: `tower-http` 0.6.11(`fs`, `set-header`)과 전이 crate 다섯(모두 MIT 또는 MIT/Apache).
- 리뷰 반영: 퍼센트 해독 뒤 경로로 판정, `.`로 시작하는 조각과 디렉터리 밖을 가리키는 링크는 404(안쪽 링크는 허용), 보안 헤더는 한 계층, `lib.rs`의 중복 단위 시험을 통합 시험으로 옮김. 웹 디렉터리는 시작 때 정규 경로로 고정(재시작해야 바뀜), 시작 오류의 따옴표 출력은 기존 시작 오류와 같은 형식이라 S2(메시지·종료 코드)에서 다룬다. `/api`의 명시 경로 셋은 `nest`가 `/api/`와 `/api//v1/health` 응답을 바꿔 유지했다.
- 시험·변이: `main.rs` 3개, `apps/api/tests/static_assets.rs` 26개, `lib.rs` 보안 헤더 목록 1개. 서버 단계 변이 13개, 시험 단계 변이 15개가 모두 잡혔다. `startup_assembly.rs`의 `SELECTION_ENV`에 `CHEMIFREE_WEB_DIR` 추가.
- 남은 P87: S2(`--compute-concurrency`, 포트 충돌 메시지와 종료 코드, `server.lock`, 시작 줄, 프로세스 시험), S3(`build:product`/`start` 스크립트, `scripts/product-server-check.mjs`, CI, README "로컬 제품으로 실행", 검증 문서, 추적표 API-01).

## 공용 `budget::Halt<E>` 정리 (T0, 동작 변경 없음)

#264·#265 리뷰에서 나온 후속이다. 중단과 거부를 가르는 사적 `Halt` 사본을 `crates/domain/src/budget.rs`의 `Halt<E>`·`interruptible`·`uninterrupted`로 합쳤다(Opus 계획).

- 옮긴 곳: `identity`, `mass`, `substructure`(경계의 일치는 계속한 뒤 위반을 보므로 `interruptible`만 씀), `stereo_inspection`, `cip/rank`·`cip/label`(변형 이름 `Reason`→`Refused`), 응용 `properties`, 공급자 `smiles/mod.rs`(리더·쓰개 공유). 각 곳은 `type Halt = budget::Halt<오류>`와 자기 `From<오류>`만 남긴다(겹침 때문에 공용 `From<E>`는 없다). SMILES의 `From<SmilesError>`는 `SmilesError`를 가진 응용 crate(`crates/application/src/smiles.rs`)에 있다.
- 그대로 둔 곳: `aromaticity`(공개 `Halt`와 `Reason` 변형을 응용과 시험이 쓰는 공개 API라서).
- 리뷰 반영: `NEVER` 감싸개들이 `uninterrupted`를 쓰고, 별칭마다 문서 주석, `uninterrupted`의 패닉 문구에 중단 값을 넣었다.
- 동작 변경 없음의 증거: 기존 시험 목록이 기준과 같고(`cargo nextest list`, 새로 더한 것은 `budget.rs` 단위 시험 다섯뿐), 전체 시험·clippy·fmt 통과, 새 공개 항목은 `budget.rs`의 셋뿐.

## chem.inchi 시간 제한 (T0, #106 작은 항목, A안)

`chem.inchi`가 `time_limit_ms`와 호스트 취소를 받는다(슬롯 없음, 응용만 변경). 제한을 맨 먼저 읽어 상한 초과는 제공자가 없어도 거부하고, `inchi_unavailable`·스냅숏·그룹·제공자 식별 거부 뒤 제공자 호출 전에 한 번, 그리고 네이티브 바인딩이 전역 호출 잠금(`NATIVE_CALL`)을 잡은 직후 C 호출 전에 한 번 더 묻는다(리뷰 지적: 잠금을 기다리는 사이 제한이 지난 요청도 끝까지 돌았다). `InchiProvider` 포트가 중단 신호를 받고 `Result<Result<_, InchiError>, Interrupted>`를 돌려준다. C 호출 자체는 중단하지 않으며(시작한 호출은 끝나고 그 응답이 선다), 상한은 등록된 `-W`뿐이다. `time_limit_ms`는 동의 요약값에 들어가지 않는다. 포트·동의 요약값·제한 아래 응답은 그대로다.

- 시험·변이: `tests/inchi_operation.rs` 다섯(제한 0과 취소는 제공자를 부르지 않음, 8001은 문서·제공자 전에 거부, 요약값 동일, 제한 아래 응답 동일), 스모크는 8001 거부만(CI에 라이브러리 없음). 호출 전 질문 제거, 호출 뒤로 옮김, `inchi_unavailable` 뒤 제한 읽기, 요약값에 제한 넣기 변이를 각각 잡는다.
- 사용자 결정 사항(후속, 요청 시): B안 요청마다 `-W`를 남은 시간으로 줄이기(제공자 식별·동의 요약값이 호출마다 바뀌고 포트 변경), D안 보조 프로세스에서 라이브러리를 돌리고 기한에 종료(유일한 실제 중단, 새 실행 파일·IPC·패키징). Opus 권고: 실제 상한이 필요하면 D, 아니면 현행 A.
- 이로써 #106의 작은 항목(읽어 돌려보기 파싱, `chem.stereo`, `chem.inchi`)이 끝났다. 남은 #106은 설계 선행의 잠금 안 저장소 I/O 이동(사용자 요청 시)과 위 B/D 결정이다.

## chem.stereo 시간 제한 (T0, #106 작은 항목)

`chem.stereo`가 네 읽기 전용 검사와 같은 `time_limit_ms`와 취소를 받는다(계산 자리는 쓰지 않음). 제한 아래의 응답은 같다.

- 도메인: `stereo_inspection::inspect_with`(`inspect`는 `NEVER` 감싸개, 비공개 `Halt`). 점검은 인스턴스 시작마다, 중심·이중결합 항목마다, 마지막 판정 앞에 한 번이다(n×(1+a+b)+1번).
- 응용: 순서는 제한 → `instance` 읽기 → 스냅숏 → 장면에 없는 인스턴스·20,000 항목 `resource_limit` → 한 번 묻기 → 잠금 밖 계산. 따라서 제한 0이어도 너무 큰 요청은 `resource_limit`이다. 중단은 `chemifree-stereo-1`을 이름으로 하는 기존 중단 응답이다.
- 시험·변이: `crates/domain/tests/stereo_inspection_interrupt.rs`, `read_only_time_limit.rs`·`read_only_without_slot.rs`의 `chem.stereo` 행. 점검 셋 제거, 응용이 `NEVER` 전달, 중단을 `document_unreadable`로, 스냅숏 뒤 제한 읽기, 자리 잡기 변이를 각각 잡는다.
- 리뷰에서 고친 것: 웹 `inspectStereo`가 다른 검사처럼 `throwIfStopped`로 중단 응답의 모양을 검사한다(`web-compute-stop-client-check.mjs`에 `chem.stereo` 경우 4개). 응용 시험에 입체 중심·이중결합이 있는 문서로 항목 점검마다 멈추는 시험과 "`instance`보다 제한을 먼저 읽는다" 시험을 더했다. CONTRACT의 동시 계산 절(슬롯 없는 목록), 점검 없는 구간(저장 기록 읽기, 마지막 판정), `document_unreadable`과 중단의 순서가 기계에 따라 다름을 적었다.
- 그대로 둔 것(후속): 자동 입체 검사는 중단을 실패한 검사(메시지와 "Check again")로 보이며 수동 패널의 중단 알림을 쓰지 않는다(`stereo-agreement.ts`의 `AgreementView`에 중단 필드가 없음. 바꾸려면 그 파일·`stereo-panel.tsx`·`web-client-check.mjs`·브라우저 스모크). 여덟째 `Halt` 복사본(공용 `budget::Halt<E>` 후보). 계산 직전 질문과 첫 인스턴스 질문의 겹침과 마지막 판정의 이웃 색인 재구성(다른 검사와 같은 구조).
- (갱신: `chem.inchi` 시간 제한은 다음 PR에서 A안으로 끝냈다.) 당시 남은 #106 작은 항목: `chem.inchi` 시간 제한. Opus 권고는 A안(네이티브 호출 직전에 한 번만 묻고, 호출과 전역 잠금 대기는 점검 없음으로 문서화, `time_limit_ms`는 동의 요약값에 넣지 않음). 요청마다 `-W`를 줄이는 B안과 보조 프로세스로 실제 중단하는 D안은 사용자 결정 사항이다.

## SMILES 읽어 돌려보기 파싱의 중단 (T0, #106 작은 항목)

SMILES 내보내기는 쓴 글을 리더로 다시 읽어 확인한다(내보내기마다 최대 7번). 지금까지 이 파싱은 중단 신호를 묻지 않아 시간 제한·취소가 끝날 때까지 기다려야 했다. 이제 묻는다. 시간 제한 아래의 결과는 같고, 가져오기는 여전히 시간 제한이 없다.

- 공급자: `Halt`·`interruptible`·`uninterrupted`·`Fail`을 `smiles/writer.rs`에서 `smiles/mod.rs`로 옮겨 리더와 쓰개가 함께 쓴다(순수 이동). `reader::parse_with(source, interrupt)`를 더했고 `parse`는 그 `NEVER` 감싸개다(가져오기가 쓴다). `analysis::interpret` 감싸개는 호출자가 없어져 지웠다.
- 점검 지점: (A) 방향족 결합이 있는 글의 방향족 해석(`analysis::interpret_with`의 기존 점검), (B) 해석 직후 한 번. 토큰 처리·고리 인식·입체와 CX 읽기는 여전히 점검 없음(CONTRACT의 SMILES 내보내기 항목).
- 쓰개: `render_with_turns`와 `recorded_stereo`의 읽어 돌려보기가 `parse_with`를 쓴다. 중단은 `Halt::Interrupted`로 올라가 기존 `time_limit`/`cancelled` 응답이 되며 `readback_mismatch`가 되지 않는다. 점검 전 거부(빈 입력, 문법 오류)는 그대로 거부다.
- 시험: `reader.rs` 안 단위 시험 5개(`NEVER`이면 `parse`와 같음, 취소는 첫 점검에서 멈춤, 점검 전 거부는 취소 아래에서도 거부, 방향족 글이 더 많이 물음, 첫 질문의 시간 제한), `smiles_write_interrupt.rs`의 `the_cco_write_asks_the_writer_and_read_back_questions`(CCO 질문 수 recorded 4→6, canonical 6→7 고정; 기존 어느 질문에서든 멈추기 시험이 새 질문까지 덮음).
- 변이: 지점 B 제거, 지점 A에 `NEVER`, 첫 점검 앞에 점검 추가, 시간 제한을 거부로 바꿈, 쓰개가 `NEVER`를 넘김 — 각각 해당 시험이 실패.
- 리뷰에서 고친 것: 기존 `the_aromaticity_model_asks_questions_in_the_recorded_style`는 읽어 돌려보기 파싱도 방향족 질문을 하게 되어 쓰개 자신의 방향족 점검을 증명하지 못한다. 그래서 `writer.rs` 단위 시험 `the_writers_own_aromaticity_model_asks_questions`(쓰개의 방향족 단계에서 거부되어 읽어 돌려보기가 없는 경로)를 더했다(쓰개 쪽 `interpret_with`에 `NEVER`를 넘기는 변이를 잡음). `NEVER`와 같은지 보는 시험은 `NEVER`가 아닌 답하는 중단으로 비교하게 고쳤다(`parse_with_an_ok_answer_returns_what_parse_returns`). CONTRACT의 canonical 점검 목록과 점검 없는 구간 목록, 리더 주석을 코드에 맞췄다.
- 그대로 둔 것(후속): 정확한 질문 수 고정(쓰개가 `NEVER`를 넘기는 실수를 잡는 장치라 유지), 같은 `Halt`/`interruptible`/`uninterrupted` 형태가 도메인·응용 일곱 곳에 반복되는 것(공용 `budget::Halt<E>`로 합칠 후보)(→ 다음 정리 PR에서 방향족만 남기고 모두 합쳤다), 읽어 돌려보기 직전 쓰개 점검과 리더 점검의 겹침(옮기면 계약 문구가 바뀜).
- 주의: 샌드박스 실행기는 작업 트리를 수정 시각을 보존해 복사하고 빌드 캐시를 공유하므로, 변이 후 `cp -p`로 되돌린 파일은 다시 컴파일되지 않을 수 있다(이번에 두 번 일어남). 되돌린 뒤 `touch`할 것.
- 남은 #106 작은 항목: `chem.inchi` 시간 제한(`chem.stereo`는 다음 PR에서 끝냈다).

## document_list_cap 시계 의존 시험 (T0, #106 작은 항목)

`crates/application/tests/document_list_cap.rs`의 휴지통 경우 둘이 WSL 호스트에서 자주 실패했다. 파일 저장소는 휴지통 이동 시각을 벽시계 밀리초로 찍는데(`file_store.rs`), 벽시계가 뒤로 감길 수 있다(측정: 40초 안에 2.9초 한 번). 시험은 1ms 쉬고 이동 순서와 목록 순서를 같다고 봤다.

- 파일 저장소 경우는 이제 상한·`truncated`·각 문서 한 번·나열된 문서가 지운 문서의 부분집합인지만 본다. 나열된 시각이 줄지 않는지 보는 단언은 응답 정렬을 지키는 것이지 저장소 시각을 확인하는 것이 아니다. `..._one_past_the_cap_keep_the_most_recent`는 `..._one_past_the_cap_are_truncated`로 이름을 바꿨다.
- 파일 저장소 시각의 해상도는 새 단위 시험 `file_store.rs`의 `trash_stamps_are_wall_clock_milliseconds`가 확인한다(이동 직전·직후 벽시계 밀리초 사이). 여러 삭제 사이의 순서는 단언하지 않는다(시계가 뒤로 가면 깨지는 바로 그 성질).
- "상한이 가장 최근 1,000개를 남긴다"는 논리 시계를 쓰는 `MemoryStore` 시험(`tests/documents.rs`의 `the_most_recently_trashed_documents_are_listed_however_full_the_trash_is`)만 전체 목록 일치로 확인한다(첫 정렬을 뒤집는 변이를 잡음). 같은 시각의 식별자 순서는 `MemoryStore` 시각을 고정한 `trashed_documents_with_equal_stamps_are_kept_and_listed_by_identifier`가 확인한다(상한 전 정렬의 동률 비교를 뒤집는 변이를 잡음; 기존 시험은 시각이 모두 달라 이 변이를 놓쳤다). 파일 저장소에서는 확인하지 않는다.
- 제품 동작은 바뀌지 않았다. CONTRACT의 휴지통 절에 같은 `deleted_at_ms`는 식별자 오름차순으로 나열·보존된다는 규칙(`list_trash`의 두 정렬과 같음)과, `deleted_at_ms`가 벽시계라 시계가 뒤로 가면 그 무렵 지운 문서는 일어난 순서가 아니라 시각 순서로 나열·보존된다는 설명을 더했다. 검증 기록 `docs/verification/list-truncated.md` 갱신.
- 리뷰 권고였던 단조 증가 시각(B)은 하지 않았다(Opus 판단): 휴지통 이동은 문서별 잠금만 잡으므로 프로세스 간 단조성에는 저장소 전체 잠금과 최고 시각 파일이 필요하고, 사용자에게 보이는 `deleted_at_ms`가 지어낸 미래 시각이 될 수 있다. 필요하면 시각과 별도의 순번을 두는 별도 이슈로 다룬다.
- 증거: 호스트에서 `document_list_cap` 10회 연속 통과, `npm run check` 전체 통과(2,578개, 이 호스트에서 처음으로 실패 없음).
- 남은 #106 작은 항목: `chem.stereo`·`chem.inchi` 시간 제한(읽어 돌려보기 파싱의 중단은 다음 PR에서 끝냈다).

## file_format.rs 분할 (T0, 열한째 PR)

`crates/providers/src/file_format.rs`(3,736줄)를 569줄 모듈 뿌리와 새 자식 열 개 `crates/providers/src/file_format/{settings,records,scene,graph,objects,changes,migrate,checks,write,read}.rs`로 나눴다(`lib.rs`, `file_store.rs`, `preference_store.rs`, 테스트는 손대지 않음). 순수 이동이며 동작은 바뀌지 않는다. 이로써 T0의 큰 파일 분할 다섯이 모두 끝났다.

- `file_format`은 crate 안 비공개 모듈이다. crate 안에서 보이던 이름 13개(`encode`, `encode_draft`, `decode`, `decode_draft`, `decode_revision`, `decode_draft_info`, `earlier_version`, `earlier_draft_version`, 저장 설정 열거형 다섯)는 `pub(crate) use`로 같은 경로에 남는다.
- 뿌리에 남은 것: 버전 목록(모듈 문서, 형식·버전 상수, 인라인 옛 버전 모듈 `v6`·`v5`·`v4`·`v2`·`v1` 바이트 그대로, `required_option`, 헤더·`Version` 해석, `earlier`). 형식 버전을 올리면 뿌리 말고도 `scene`(현재 형태)·`checks`(버전별 필드)·`read`(버전별 분기)를 고친다. 뿌리는 인라인 옛 모듈이 `use super::{..}`로 쓰는 `records`·`scene`·`settings` 이름을 비공개로 가져오므로 뿌리와 자식이 서로 의존한다.
- 자식: 저장 형태 `settings`·`records`(버전 공용 기록, 버전 2·3 껍데기, 기록 트레이트; 버전 4–6 껍데기는 인라인 모듈에 남음)·`scene`(버전 30 문서), 코덱 `graph`·`objects`·`changes`, 이주 `migrate`, 버전별 원시 JSON 검사 `checks`, 진입점 `write`·`read`.
- 가시성: 저장 형태는 불변식 없는 serde 데이터이고 코덱이 필드를 직접 만들고 읽으므로, 도메인 분할과 달리 구조체를 뿌리 밖으로 옮기고 컴파일러가 요구한 곳에 `pub(super)`를 붙였다. 필드 163개와 항목 97개(records 필드 64·항목 33, scene 99·27, 나머지 자식은 항목만). 모두 `file_format` 안에서만 보이며 `pub`·`pub(crate)`로 넓힌 항목은 없다(Opus 권고, 대안은 뿌리 약 1,200줄).
- 허용한 차이: rustfmt가 `pub(super)` 때문에 100열을 넘은 시그니처 3개(`objects.rs`의 `read_fragment_display`·`read_scene_state`, `checks.rs`의 `refuse_earlier_captions`)를 다시 감쌌다.
- 리뷰에서 고친 것: `read.rs` 문서 주석 셋의 "1 to 26"을 코드(`earlier`가 1–29)에 맞게 "1 to 29"로 고쳤다. 그대로 둔 것(후속): `version` 오류 문구의 손으로 나열한 버전 목록(테스트가 고정), 버전 하나에 여러 곳을 고치는 `Version` 구조, 옛 기록 트레이트 구현의 위치(`graph`)와 `UnmarkedBondState` 변환의 위치(`records`).
- 증거: (TG1) 이동한 줄이 기준(2394312e)과 같다(가시성 접두와 위 재감싸기만); (TG2) 소비자 무변경; (TG3) `pub(crate)` 집합 13개 그대로; (TG4) 테스트 목록이 기준과 같고 워크스페이스 nextest 2,578개 통과; `npm run check`.
- 남은 T0: 이슈 #106의 작은 항목, 설계 선행의 잠금 안 저장소 I/O 이동(요청 시). 분할 후속: `Draft::apply`·`dispatch`·`to_command`·`DocumentClient` 분해, 결과 형식 위치 정리.

## document.rs 분할 (T0, 열째 PR)

`crates/domain/src/document.rs`(4,068줄)를 302줄 모듈 뿌리와 새 자식 열 개 `crates/domain/src/document/{entities,command,error,change_set,content,history,accessors,lifecycle,draft,apply}.rs`로 나눴다(기존 자식 `abbreviation`·`fragment_display`·`persistence`와 `lib.rs`, 다른 crate는 손대지 않음). 순수 이동이며 동작은 바뀌지 않는다.

- `document`는 공개 모듈이라 옮긴 공개 항목 27개를 모두 이름으로 다시 내보낸다. `chemifree_domain::document::<이름>`·`crate::document::<이름>` 경로는 그대로다.
- 뿌리에 남은 것: 모듈 문서, 상수 18개, `DocumentId`, `serial_id` 매크로와 ID 형식 넷, 자식이 비공개 필드나 튜플 생성자를 쓰는 정의(`Content`, `Draft`, `Created`, `Direction`, `unique`, `DocumentParts`, `RestoreError`, `Document`), 인라인 단위 테스트 하나(`use crate::stereo_group::GroupKind;` 한 줄 추가).
- 자식: 값 형식 `entities`, 명령 `command`, 오류 `error`, 변경 집합 `change_set`, `impl Content` `content`, 적용·undo·redo `history`, 읽기 접근자 `accessors`, 생성·복원 `lifecycle`, `Draft` 도우미 `draft`, `Draft::apply` `apply`. 메서드를 더하는 자식은 각자 `impl Document`/`impl Draft` 블록을 연다. 공개 항목은 뿌리 경로(`use super::{..}`)로 가져오고, `pub(super)` 도우미는 `super::<자식>::<항목>`으로 가져온다(`history` → `change_set`, `lifecycle` → `history`뿐). `entities`와 `error`는 서로를 쓴다.
- 가시성: 컴파일러가 요구한 `pub(super)` 42개(entities 3, change_set 5, content 15, history 2, draft 16, apply 1). `pub`·`pub(crate)`로 넓힌 항목은 없다(공개 선언 집합이 기준과 같다).
- 허용한 차이: rustfmt가 `pub(super)` 때문에 100열을 넘은 시그니처 4개(content 1, draft 2, history 1)를 다시 감쌌다. 자식에서 해석되지 않는 문서 링크 둘은 대상만 바꿨다(`command.rs`의 `StereoError::*` 넷은 문서 끝 참조 정의로, `change_set.rs`의 `HISTORY_CHANGE_LIMIT`은 `super::` 경로로). 계획의 S8 범위는 메서드를 닫는 기준 3538행을 빠뜨렸고, 구현은 그 줄을 포함했다.
- `apply.rs`(771줄)는 600줄 목표를 넘는다. `Draft::apply`가 약 700줄 함수 하나라서 순수 이동으로는 나눌 수 없고, 명령 묶음별로 나누는 것은 후속이다.
- 증거: (TG1) 이동한 줄의 다중집합이 기준(154cb18e)과 같다(impl 머리·닫는 괄호와 위 허용 차이만); (TG2) 기존 자식과 `lib.rs` 무변경, 바뀐 추적 파일은 `document.rs` 하나; (TG3) 공개 선언 집합 같음, 새 `pub(super)` 42개, 자식의 공개 항목 27개 모두 재내보냄, `cargo doc` 새 경고 없음; (TG4) `cargo nextest list --workspace`가 기준과 같음; `npm run check`.
- 남은 T0: 이슈 #106의 작은 항목, 큰 파일 분할 1(`crates/providers/src/file_format.rs`), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## operations.rs 분할 (T0, 아홉째 PR)

`crates/application/src/operations.rs`(3,416줄)를 553줄 모듈 뿌리와 새 자식 아홉 개 `crates/application/src/operations/{reply,catalog_table,catalog,backend,molfile,chem_properties,chem_aromaticity,dispatch,property_tests}.rs`로 나눴다(기존 자식 14개, `lib.rs`, `documents.rs`, `contract/`는 손대지 않음). 순수 이동이며 동작은 바뀌지 않는다.

- 뿌리에 남은 것: 모듈 문서, 자식 선언과 재내보내기 목록, 모든 자식이 `super::<항목>`으로 쓰는 공통 부분(`OPERATION_CONTRACT`, `ENVELOPE_FIELDS`, `parameters`, 실패·진단 도우미, `Known`, `execute`·`execute_with`, 시간 제한 도우미 셋). 메서드는 메서드로 남고 새 자식마다 `impl Application` 블록을 연다(기존 자식과 같음).
- 의존: reply는 뿌리의 `diagnostic`·`protocol_error`를 쓰므로 뿌리와 서로 의존한다(뿌리와 기존 자식 사이와 같음). catalog_table → reply이고 뿌리가 그 `entry`를 가져온다. catalog → catalog_table·reply·cip, backend·molfile·chem_properties·chem_aromaticity는 공통 부분과 reply를 쓰고, dispatch는 각 연산 파일의 매개변수 형식을 가져오며 `row`·`operation_catalog`는 메서드로 부른다. 새 파일은 명시적 가져오기만 쓴다(glob 없음). 사용처가 하나인 도우미 일부(`indexed_failure`, `ct_mapping`)는 뿌리에 남겼다.
- 가시성: 컴파일러가 요구한 `pub(super)` 25개(catalog_table 11, catalog 1, backend 3, molfile 5, chem_properties 2, chem_aromaticity 2, dispatch 1)뿐이고 `pub`·`pub(crate)`로 넓힌 항목은 없다. 아무도 쓰지 않던 crate 경로 8개가 없어졌다: 옛 뿌리에 정의된 결과 형식 7개(`ValenceResult`, `ValenceAtom`, `PropertiesResult`, `PropertyValenceWarning`, `CtPreviewResult`, `CtExportResult`, `CtExportMapping`)는 `crate::operations::<이름>` 재내보내기가 쓰이지 않는 `pub use`(`-D warnings` 오류)라 이제 `operations` 안에서만 보이고, 별칭 `TemplateReplacement`는 뺐다. `lib.rs`는 원래 어느 것도 내보내지 않았다.
- 허용한 차이: rustfmt가 `pub(super)` 때문에 100열을 넘은 `molfile.rs`의 `ct_format_alias` 시그니처를 다시 감쌌다; `property_tests`는 들여쓰기가 줄고 rustfmt가 몇 줄을 다시 감쌌다(토큰은 같음, 모듈 경로·테스트 ID 그대로); 뿌리 모듈 문서의 "the dispatcher below"를 `operations/dispatch.rs`로 고쳤다.
- `dispatch`는 `dispatch.rs`에 한 함수로 남는다(약 370줄). 새 연산은 여전히 이 함수를 고친다. 쪼개는 것은 후속이다. chem.validate·chem.properties·chem.aromaticity·chem.identity·MOL/SDF의 결과 형식은 `reply.rs`에 남았다(그 연산을 바꾸면 `reply.rs`도 고친다); 기존 자식처럼 각 연산 파일로 옮기는 것도 후속이다.
- 증거: (TG1) 이동한 줄의 다중집합이 기준(bdfb22f6)과 같다(새 줄은 impl 머리·닫는 괄호, 위 허용 차이만); (TG2) `property_tests` 토큰 동일; (TG3) 기존 자식·`lib.rs`·`documents.rs`·`contract/` 무변경; (TG4) `cargo nextest list`가 기준과 같다(1,152줄), `cargo doc` 경고 0 — rustdoc 차이는 재내보내기 리디렉트 스텁 22개가 `operations/reply/` 아래로 옮겨진 것과 `Application` 페이지의 impl 절 구분(메서드 집합 같음)뿐; (TG5) 가시성 25개·새 `pub(crate)` 0·뺀 별칭 8개 모두 `lib.rs`에 없음; `npm run check`.
- 남은 T0: 이슈 #106의 작은 항목, 큰 파일 분할 2(`crates/domain/src/document.rs`, `crates/providers/src/file_format.rs`), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## contract.rs 분할 (T0, 여덟째 PR)

`crates/application/src/contract.rs`(3,067줄)를 `crates/application/src/contract/{request,chemistry,stereo,settings,scene,parse,command,view,convert,response}.rs` 열 파일로 나눴다. 순수 이동이며 동작은 바뀌지 않는다. 원래 파일은 모듈 문서, 비공개 자식 모듈 10개, 재내보내기 목록(`pub use` 86 이름, `pub(crate) use` 13 이름)만 가진 55줄 모듈 뿌리라 `crate::contract::<이름>`과 `chemifree_application::<이름>` 경로는 그대로다.

- 자식끼리는 `super::<자식>::<항목>`으로만 참조하고, 다른 자식이 쓰는 항목 17개(`Refusal`, parse 함수 13개, `font_view`, stereo 상수 2개)와 `Refusal`의 필드 4개를 `pub(super)`로 열었다. 의존: request·chemistry·stereo가 잎, settings → request, scene → settings, command·view·response·parse는 앞의 것들을 쓰고, convert(`to_commands`·`to_command`)는 command·parse·scene·settings를 쓴다.
- 아무도 쓰지 않던 crate 안 재내보내기 셋(`FragmentDisplayRunDto`, `FragmentDisplayView`, `GROUP_NUMBER_RANGE`; `lib.rs`는 원래 내보내지 않았다)은 뺐다. 항목은 자식 안에 남고 `GROUP_NUMBER_RANGE`는 `parse` 안의 비공개 상수가 되었다. `view.rs`의 `query_label` 문서 링크는 경로를 직접 쓴다. rustfmt가 `parse.rs`의 두 시그니처(`atom_kind`, `reference`)를 다시 감쌌다(토큰은 같음).
- `to_command`는 `convert.rs`에 한 함수로 남는다(약 560줄). 새 트랜잭션 명령은 여전히 이 함수를 고친다. 쪼개는 것은 후속이다.
- 증거: (1) 이동한 코드 비교 — 원본의 항목이 모두 정확히 한 자식에 같은 본문으로 있다(가시성 접두와 위 rustfmt 재감싸기 제외); (2) 경로 탐침 — 모든 기존 공개 경로가 컴파일된다; (3) rustdoc 비교 — 차이는 재내보내기 리디렉트 스텁 84개의 위치(`contract/<f>.html` → `contract/<자식>/<f>.html`)뿐이고 대상은 같다; (4) `npm run check` 통과. 줄 이력은 `git blame -C -C` 또는 `git log -L`로 따라간다.
- 남은 T0: 이슈 #106의 작은 항목, 큰 파일 분할 3(`crates/application/src/operations.rs`, `crates/domain/src/document.rs`, `crates/providers/src/file_format.rs`), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## document-contract 분할 (T0, 일곱째 PR)

`apps/web/src/lib/document-contract.ts`(4,215줄)를 `apps/web/src/lib/document-contract/{model,guards,responses,readers,inspection,editing,interchange,transport,client}.ts` 아홉 파일로 나눴다. 순수 이동이며 동작은 바뀌지 않는다. 원래 파일은 명시적 이름 재내보내기만 가진 배럴(66줄, `export *` 없음, 코드 없음)이라 가져오는 쪽 100곳(앱 69, 스크립트 29, 브라우저 픽스처 5)은 그대로다.

- 의존 방향: model → guards → responses → readers → {inspection, editing} → interchange → transport → client. 새 파일끼리는 `@/lib/document-contract/<파일>`로만 가져오고 배럴은 가져오지 않는다. `index.ts`는 없다(Node 별칭 훅이 디렉터리를 찾지 않는다).
- 순환을 끊은 방법(동작 변경 없음): `firstDiagnostic`을 오류 모델 옆으로, `isCountOrNull`을 기본 가드로 옮기고, `isDocumentResponse`와 응답 읽기를 한 파일에 두고, `snapshotOrigins`의 값 형식을 `{client: DocumentClient}`에서 `{client: object}`로 바꿨다(런타임에서는 지워지는 형식 주석).
- `DocumentClient`는 `client.ts`에 한 클래스로 남는다(약 2,000줄). 쪼개면 순수 이동이 아니므로 후속으로 둔다. `scene-clipboard-contract.ts`가 배럴을 가져오는 기존 순환도 그대로다(최상위에서 서로를 쓰지 않는 동안만 안전).
- 증거: (1) 내보내기 표면 비교 — 기준(c68c189c)과 새 트리에서 이름·종류·형식, 런타임 내보내기 키, 모든 런타임 내보내기와 `DocumentClient` 메서드의 `Function.toString`을 뽑아 비교한 출력이 완전히 같다(158 이름); (2) 이동한 줄의 다중집합 비교 — 코드 줄은 `snapshotOrigins` 주석 한 쌍만 다르고(헤더 주석 몇 줄 차이는 의도), 가져오기 DAG에 되돌아가는 간선이 없고 새 파일을 배럴 밖에서 가져오는 곳이 없다; (3) `npm run check` 통과(lint, 타입, 클라이언트 878개 검사, 웹 빌드, 계약·적합성·추적성·로드맵), 브라우저 스모크와 label-{weight,style,shadow,underline,outline}·compute-stop·attach-ring·caption 점검 통과. 줄 이력은 `git blame -C -C` 또는 `git log -L`로 따라간다.
- 남은 T0: 이슈 #106의 작은 항목, 큰 파일 분할 4(`crates/application/src/contract.rs`, `operations.rs`, `crates/domain/src/document.rs`, `crates/providers/src/file_format.rs`), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## 조립 코드 통합 (T0, 여섯째 PR)

API·CLI·conformance 실행기가 같은 구성 체인을 손으로 되풀이하고 `inchi_config.rs`가 api와 cli에 똑같이 있었다. 새 crate `crates/host`(패키지 `chemifree-host`, application·providers·clap에 의존)가 하나로 모은다. 동작은 바뀌지 않는다.

- `LocalApplication`(별칭 한 곳), `LocalStores`(데이터 디렉터리의 파일 저장소: `new`, `prune_stale_temporaries`, `documents_directory`), `local_application(stores)`(PNG 디코더, 교환·CTfile·SMILES 코덱, 파일 환경설정), `with_selected_providers(app, model_data_root, model_trusted_registry, inchi)`(사용자가 고른 DATA 레지스트리, 그다음 InChI), `InchiArgs`(두 어댑터의 같은 파일을 옮김; 플래그·환경 변수·도움말·stderr 문구 그대로).
- 어댑터에 남은 진짜 차이(플래그로 만들지 않음): API와 conformance 실행기는 시작할 때 오래된 임시 파일을 정리하고 CLI는 정리하지 않는다(기록된 이유 없음; 특성화 테스트가 고정했으니 바꾸려면 동작 변경 PR로). conformance는 계산 한도를 상한(1시간)으로 두고 DATA·InChI를 고르지 않으며 픽스처 케이스에만 합성 레지스트리를 쓴다. 데이터 디렉터리 해석과 오류 문구, clap 선언(CLI만 `global = true`), 토큰·바인드·초안 기록기·명령 분배도 어댑터에 있다.
- 호출 순서가 셋 바뀌었다(정리가 두 저장소 생성 뒤로, DATA 레지스트리 선택이 `Application::new` 뒤로, conformance의 `with_compute_limits`가 환경설정 뒤로). 생성자는 I/O가 없고(`file_store.rs`·`preference_store.rs`의 `new`) 레지스트리 선택은 출력하지 않아 관찰할 수 없다(소스 확인).
- 증거: `--help`·`--version`과 하위 명령 도움말 출력이 이전과 같다, conformance 보고서가 이전과 같다(119 케이스), `cargo tree -e features`에서 api·cli·host에 `conformance-fixtures`가 없다, 계약 스모크 통과. 특성화 테스트 `apps/api/tests/startup_assembly.rs`, `apps/cli/tests/startup_assembly.rs`, conformance `running.rs`의 사례는 옮기기 전 코드에서 먼저 통과시켰고 그 뒤 수정하지 않았다. host 단위 테스트(8개, 뮤테이션 5개 잡음).
- 새 루트(제품 서버 P87, MCP)는 같은 함수를 쓴다. `InchiArgs::configure`는 표준 오류에 쓴다(stdio를 쓰는 루트는 유의).
- 남은 T0: 이슈 #106의 작은 항목, 큰 파일 분할 5, 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## 로드맵 HTML 동기화·일치 검사 (T0, 다섯째 PR)

`docs/roadmap/implementation-roadmap.html`은 JSON 전체를 `<script id="roadmap-data" type="application/json">` 한 줄에 싣는다. 지금까지 손으로 맞췄는데, 어긋나면 오류 없이 옛 로드맵이 보인다. `scripts/roadmap-html.mjs`가 이를 맡는다.

- 로드맵 JSON을 고친 뒤 `node scripts/roadmap-html.mjs --write`로 HTML의 데이터를 다시 쓴다(JSON은 건드리지 않고 HTML의 나머지 바이트는 그대로). JSON 쪽 검사가 하나라도 실패하면 아무것도 쓰지 않는다.
- `npm run test:roadmap`(`--check`)은 `npm run check`에 들어 있다: JSON이 정규 텍스트(`JSON.stringify(data, null, 1)`+개행)이고, 압축 직렬화에 `</`가 없고, 행 id가 문자열·중복 없음, `tracks.order[].rows`가 모두 행 id이며, 내장 데이터가 JSON과 깊은 비교로 같다. 로드맵 내용이 옳은지는 확인하지 않는다.
- 테스트: `scripts/roadmap-html.test.mjs`(17개, `test:checks`에 포함; 저장소의 실제 쌍이 통과하는 사례가 동기화 보호다). 뮤테이션 17개를 모두 잡았다.
- 남은 T0: 이슈 #106의 작은 항목, 구조 정리(큰 파일 분할 5), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## 웹 중단 표시 (T0, 넷째 PR)

서버가 보내는 `time_limit`·`cancelled` 중단 응답을 웹이 실제로 구분해 보여 준다. 웹은 여전히 `time_limit_ms`를 보내지 않는다(서버 기본 5초). 서버 코드는 바꾸지 않았다(주석 한 줄만).

- 범위: 웹이 실제로 부르는 일곱 가지: `chem.properties`, `chem.aromaticity`, `chem.aromaticity_convert`, `chem.identity`, `chem.substructure`, `chem.cip`(저장 범위, Stereo 패널 스위치), SMILES 내보내기. MOL/SDF 내보내기는 시간 제한이 없어 제외. UI가 없는 연산에는 UI를 만들지 않았다.
- 리더 `apps/web/src/lib/compute-stop.ts`(`readComputeStop`): `outcome: "error"`, 진단 정확히 하나(`time_limit`+`details.limit_ms`(0 이상 정수) 또는 `cancelled`), `path` null, `result` null, 빈 `loss_report`, 연산의 `model_id`, 정수 `document_revision`(변환은 null도 허용). 중단 코드인데 모양이 다르면 `incompatible_response`로 거절하고, 다른 거절(`resource_limit` 등)은 중단으로 읽지 않는다. `ComputeStopped`(ApiError 하위)는 `document-contract.ts`에 있고 각 클라이언트 메서드가 자기 결과 확인 전에 `throwIfStopped`를 부른다(SMILES는 `exportSmiles`에서만, 가져오기와 공유하는 `smilesReply`에는 넣지 않았다).
- 표시: 공용 `ComputeStopNotice`(기본 변형 Alert, 오류 스타일 아님, 제목 "Stopped at the time limit (N ms)"/"Cancelled", 재시도 버튼). 패널은 이전 결과를 지운다(substructure는 `stopped` outcome이 이전 `found`를 대체). 변환 중단은 페이지 수준 알림(제목 같음, Dismiss, 재시도는 기존 Convert 버튼). CIP는 "CIP labels stopped at the time limit (N ms). No labels are shown."/"CIP labels cancelled. No labels are shown."와 기존 "Try CIP labels again"; 다른 실패는 "CIP labels unavailable: …" 그대로.
- 테스트 계층은 기존 것(Vitest 추가 안 함): `scripts/web-compute-stop-client-check.mjs`(node:test, `web-client-check.mjs`가 불러옴), 새 브라우저 하네스 `scripts/web-compute-stop-check.mjs`(`npm run test:browser:compute-stop`, CI browser job에 단계 추가), `scripts/browser-smoke.mjs`의 CIP·변환 중단 두 구간. 모든 중단 응답은 모의다. 검증 기록: `verification/p41-web-stop-display.md`.
- 한계(문서화): SMILES 중단 알림은 도면에 묶이지 않아 다음 쓰기나 스타일 변경까지 남는다(기존 SMILES 오류와 같다). 변환 중단의 `document_revision`이 null인 것은 서버의 비약속 동작이라 웹이 정수·null 모두 받는다(#106에 후속).
- 남은 T0: 이슈 #106의 작은 항목, 구조 정리(큰 파일 분할 5), 설계 선행의 잠금 안 저장소 I/O 이동(요청 시).

## T0 진행: 잠금 배치 (P41, 셋째 PR)

사용자 요청("다음 단계 진행해")으로 시작했다. 응답은 이전과 같고 일이 도는 자리만 바뀐다. 범위는 다섯 가지다.

- `Document::without_history`(도메인): id·revision·내용·선택·카운터를 두고 undo·redo만 뺀 복사본. `analysis_snapshot`(chem.properties·chem.stereo·MOL/SDF 내보내기)과 `save_as`의 원본 복사가 쓴다. 뷰는 여전히 `respond(session)`이라 이력 깊이를 그대로 보고한다. draft 작업(`DraftTask::for_session`)은 이력을 저장하므로 그대로 복제한다.
- `write_draft`: 복구 조회(`self.recovery`)를 세션 표를 잡기 전으로 옮겼다(문서 turn은 쥔 채). 조회 결과와 `writing()`은 표를 다시 잡은 한 번의 구간에서 함께 게시한다. 같은 문서의 응답은 조회가 draft 소유권을 쥔 동안 표를 쥔 채 기다릴 수 있다(문서에 적었다).
- 파일 저장소: `save`가 저장 잠금을 쥔 채 새 파일의 stamp와 revision을 캐시에 기록한다. 저장 직후 첫 clean-copy 확인이 파일 읽기가 아니라 stat이다. 캐시가 틀려도 새로고침이 늦어질 뿐 저장의 base 확인은 파일에서 읽는다.
- 잠금 안에 남긴 것(문서화함): 세션 새로고침 읽기, 첫 열기 로드, 닫힌 문서 그래프 읽기(`graph_readonly`), 응답마다의 draft 조회, 생성·복사 커밋. 새 상태(세대·에포크·슬롯 예약)가 필요해 설계 선행의 별도 PR로 미룬다. `chem.validate`는 복사가 계산만큼 선형이라 옮겨도 이득이 없어 그대로 둔다. 문서 목록의 `saved_at_ms`는 표 밖이다(이슈 #106 항목 정정).
- 결정(리드, Opus 추천): 위 미룬 항목과 `chem.validate` 유지 두 가지는 사용자 확인 대상이다. 새 잠금 메커니즘은 ARCHITECTURE의 "다중 사용자 서비스에서만 문서별 잠금" 원칙과 부딪혀 사용자 요청 시에만 시작한다.
- 테스트(새 파일): `crates/domain/tests/history_free_copy.rs`, `crates/application/tests/analysis_history_free.rs`, `draft_lookup_outside_table.rs`(지연 저장소 + 래치, 시계 창 없음), `crates/providers/tests/stored_revision_own_commit.rs`. 검증 기록: `verification/p41-lock-placement.md`.
- 남은 T0: 이슈 #106의 작은 항목, 구조 정리(큰 파일 분할 5), 설계 선행의 잠금 안 저장소 I/O 이동(사용자 요청 시).

## T0 진행: SMILES 내보내기의 시간 제한·취소 (P41, 둘째 PR)

범위는 `document.export`의 `format: "smiles"`(두 style) 하나다. 다른 형식(MOL/SDF, CDXML, CDX, SVG)은 시간 제한이 없고 `time_limit_ms`를 알 수 없는 매개변수로 거절한다. 첫 PR의 패턴을 따른다: 선택 `time_limit_ms`(기본 5초, 최대 8초, 최대 검사는 문서를 읽기 전, 거절은 style의 `model_id`를 적는다), 동시 계산 슬롯 없음, 점검 한 번 뒤 잠금 밖 쓰기.

- 순서: 매개변수 오류, `not_running`, 시간 제한 거절, 문서 읽기, 쓰기(중단 가능), 코덱 거절, 동의 거절. 중단은 `outcome: "error"`, `result: null`, 스냅숏 revision, style의 `model_id`, `time_limit` 또는 `cancelled`이고 `loss_report`·`loss_digest`가 없으며 `accepted_losses`를 보지 않는다(중단은 손실도 동의도 아니다). export의 다른 오류 응답은 `model_id`가 계속 null이다.
- 포트: `SmilesCodec`에 필수 메서드 `write_interruptible(graph, style, groups, interrupt) -> Result<Result<SmilesWrite, SmilesError>, Interrupted>`가 생겼다. 기본 구현이 없어서 구현체가 한도를 조용히 무시할 수 없다. 저장소 안의 구현체는 `OpenSmilesCodec` 하나이고, 저장소 밖 구현체는 이 메서드를 추가해야 한다.
- 제공자 쓰기: 모듈 안 `Halt`로 중단을 환불과 구분한다(`readback_mismatch`·`canonical_limit`은 중단이 만들지 않는다). 점검은 렌더 패스마다, 읽어 돌려보기 파싱 앞, 저장된 입체 기록마다, 방향 결합 배치 앞, 최종 입체 읽기 앞, 정규형의 정체성 검색(`identity::chemical_form_with`)과 방향족 인식(`analysis::interpret_with`)이다. 리더는 가져오기와 공유라 중단 불가이고 내보내기마다 최대 7번 파싱한다(CONTRACT에 적었다). (2026-11 갱신: 읽어 돌려보기 파싱은 이제 `reader::parse_with`로 중단된다. 맨 위 절 참고.)
- 웹 SMILES 패널은 `time_limit_ms`를 보내지 않아 기본 한도를 받는다. 지금 상한 안에서는 걸릴 가능성이 아주 낮지만 느린 환경에서는 이론상 `time_limit`이 나올 수 있고, 웹은 그 코드를 구분해 보여 준다(위 "웹 중단 표시" 절).
- 검증 기록: `verification/p41-read-only-time-limit.md`의 "SMILES export" 절.
- 남은 P41 항목: 이슈 #106의 작은 항목. 그 뒤 T0의 구조 정리가 이어진다. (잠금 배치는 셋째 PR, 웹 표시는 넷째 PR에서 끝났다.)

## T0 진행: 읽기 연산의 시간 제한·취소 (P41, 첫 PR)

2026-11-10에 사용자가 T0 시작을 요청해 첫 PR을 만들었다. 범위는 `chem.aromaticity`, `chem.identity`, `chem.substructure`, `chem.properties` 네 연산이다. SMILES 내보내기는 포트 변경이 필요해 다음 PR이다.

- 네 연산이 선택 매개변수 `time_limit_ms`(기본 5초, 최대 8초, `chem.cip`과 같은 `ComputeLimits`)를 받는다. 최대값 검사는 문서를 읽기 전에 하고, 거절 응답은 연산의 `model_id`(identity는 `mode`에 따른 모델)를 적는다. 순서는 한도 해석, 잠금 아래 스냅숏, 잠금 해제, 점검 한 번, 잠금 밖 계산이다. 동시 계산 슬롯은 쓰지 않는다.
- 중단은 `outcome: "error"`, `result: null`, 분석한 스냅숏의 revision(identity는 source, substructure는 query), `time_limit`(`details.limit_ms`) 또는 `cancelled` 진단 하나다. 한도 아래에서는 응답이 이전과 같다(점검 지점은 작업량을 세지 않는다). 재생 기록이 없고 문서를 바꾸지 않는다.
- 도메인: `identity::canonicalize_with`·`canonicalize_chemical_with`, `substructure::find_with`, `Composition::distribution_with`가 `Result<Result<T, ModelError>, Interrupted>`를 돌려주고 기존 함수는 `NEVER` 래퍼다. `IdentityError`·`MatchError`·`MassError`·`PropertiesError`에 새 변형은 없다. `chem.aromaticity`는 이미 있던 `perceive_with`를 쓴다.
- **결정(내가 정함, 2026-11-11 리뷰 뒤 바꿈)**: 네 연산은 동시 계산 슬롯을 쓰지 않는다. 처음 계획(Opus 권고)은 `chem.cip`처럼 슬롯을 쓰는 것이었으나, 코어가 1–2개이고 긴 변환이 슬롯을 잡은 환경에서는 빠른 검사가 `time_limit`을 받을 수 있고 웹이 아직 그 코드를 보여 주지 않는다. Codex와 code-review 둘 다 이를 지적했다. 시간 제한과 취소(호스트 종료 포함)만 두고 동시성은 이전과 같다. 나중에 슬롯을 주는 것은 조이는 변경이며 웹 표시가 먼저다. 이 선택은 사용자 확인 대상으로 남긴다.
- 점검 없는 구간(그래프 복사, 대상 전체의 고리 인식, 정체성 그래프 구성, 부분구조 후보 사전 필터, 원자가 검사, 1,024 후보·작업 단위 사이)은 측정하지 않았고 지연을 약속하지 않는다.
- 웹은 이 요청들에 `time_limit_ms`를 보내지 않는다(기본 한도). 두 코드의 웹 표시는 넷째 PR에서 납품했다.
- 이 PR 뒤에 남은 P41 항목: 이슈 #106의 작은 항목들(SMILES 내보내기, 잠금 배치, 웹 표시는 뒤의 PR들에서 끝났다).
- 검증 기록: `verification/p41-read-only-time-limit.md`.

## 2026-11-10 트랙·아키텍처 재검토 (계획 기록, 코드 변경 없음)

이 절은 계획과 문서만 바꾼 기록이다. 기능, 계약, 코드 동작은 그대로다. 아래의 실행 순서와 렌더러 방향은 **계획 기준**이며 어느 것도 시작하지 않았다. 트랙을 시작하는 것은 사용자의 요청이다.

**어디에 적혀 있는가**

- 실행 순서(트랙 T0–T9, 행, 대략의 PR 수): `roadmap/implementation-roadmap.json`의 `tracks`. 로드맵 HTML의 "실행 순서(트랙)" 표가 같은 내용을 보인다.
- 구조 결정과 근거: [ARCHITECTURE.md](ARCHITECTURE.md). 현재 코드 구조를 설명하는 문서는 이것이며 `architecture.html`은 scaffold 시점의 스냅숏이다.
- 남은 작업 묶음: 이슈 #106(P41과 런타임), #249(화학·코덱, P17–P24), #250(입체, P25–P28).

**트랙 순서**

14개 phase와 103개 행은 그대로다. 순서와 대략의 PR 수만 정했다. PR 수는 지금까지의 속도로 어림한 값이며 트랙을 시작할 때와 진행 중에 다시 나눈다.

| 순서 | 트랙 | 행 | PR(대략) |
| --- | --- | --- | --- |
| T0 | P41 마감과 구조 정리 | P41 | 12–15 |
| T1 | M1 닫기 | P87, P42, P48, P17, P19, P34 | 14–26 |
| T2 | 로컬 MCP | P82 | 4–7 |
| T3 | 편집기 출력 | P38, P39, P40, P36, P37 | 22–38 |
| T4 | 배치 전체 | P43–P47 | 20–35 |
| T5 | 반응 | P49–P52 | 15–25 |
| T6 | 명명 | P53–P57 | 25–40 |
| T7 | 물성·NMR | P58–P67 | 37–62 |
| T8 | 고급 문서·형식 | P68–P81 | 42–70 |
| T9 | 자동화·출시 | P83–P86, P88, P89 | 20–35 |

- T0의 내용: P41 잔여(읽기 연산 aromaticity·identity·substructure·properties·SMILES 내보내기의 시간 제한과 취소 — 앞의 네 연산은 첫 PR에서 납품, 잠금 배치는 셋째 PR, 웹 표시는 넷째 PR에서 납품, 나머지 잠금 안 저장소 I/O는 설계 선행 별도 PR)와 구조 정리(조립 코드 통합 1은 여섯째 PR(crates/host)에서 납품, 큰 파일 분할 5(`document-contract.ts`는 일곱째 PR, `contract.rs`는 여덟째 PR, `operations.rs`는 아홉째 PR, `document.rs`는 열째 PR, `file_format.rs`는 열한째 PR에서 납품, 모두 완료), 로드맵 HTML 동기화 스크립트와 일치 검사 1은 다섯째 PR에서 납품). 구조 정리는 동작을 바꾸지 않는다.
- T1에서 제품 서버(P87)는 끝났다(2026-11-14). 배치 준비·사슬·단순 고리(P42)를 먼저 한다. P38의 M1 게이트는 현재의 bounded SVG export로 판정하고 P38의 마감은 T3 맨 앞으로 옮겼다.
- T2의 MCP는 실행 중인 로컬 서버의 클라이언트로 붙는다. 그래서 P87이 먼저다.
- 화학·입체 심화(P18, P20–P28의 남은 범위와 P17·P19에서 T1의 제한된 마감에 넣지 않은 범위)는 별도 트랙이 아니다. 뒤 트랙이 필요로 할 때 해당 행을 다시 연다(예: 명명은 P18·P26, 반응 코덱은 P21·P28).
- W01–W05(조건부 호환)와 S01–S07(선택 확장)은 일정에 넣지 않았다.
- 트랙은 `depends_on`을 대체하지 않는다. 트랙 순서는 우선순위이고 표의 행 나열은 실행 순서가 아니다. 행을 시작할 수 있는지는 `depends_on`이 정한다. 선행 행이 `in_progress`이면 그 행이 이미 납품한 제한 범위를 선행 조건으로 삼고(예: P48은 P21·P23·P28의 현재 코덱 범위와 P38의 현재 SVG export 위에서 한다), 그것으로 부족하면 선행 행을 먼저 다시 연다.
- M1의 게이트 목록은 그대로다(P38 포함). P38 게이트만 현재의 bounded SVG export로 판정한다고 로드맵의 M1 설명에 적었다. P38 행은 T3에서 마감할 때까지 `in_progress`다.

**구조 재검토의 결론**(근거와 수치는 ARCHITECTURE.md)

- 유지: 레이어와 포트(domain → application → providers, 진입 어댑터가 조립), 단일 연산 표면(`Application::execute`, HTTP `POST /api/v1/operations`, CLI `chemifree operations`), 세션·잠금 모델, 버전이 있는 파일 형식과 메모리 내 이전.
- 문서 모델: 그래프 하나와 페이지 하나는 상수(`MOLECULE_ID`, `PAGE_ID`)다. 다중 페이지(P40)와 반응 역할(P49)은 각각 파일 형식 이전을 포함한 모델 확장 PR로 시작한다.
- 렌더러(계획 기준, T3 시작 전까지 바꿀 수 있다): 지금은 웹 TypeScript 기하와 그 Rust 포트(SVG export) 두 구현이 있고 parity fixture(골든 문서 13개)로 묶여 있다. 계획 기준은 Rust 배치를 단일 원본으로 삼는 것이다. `render.scene`이 배치(`DrawingLayout`)를 돌려주고 웹이 그것을 칠하며, 새 객체 종류는 Rust에만 구현하고, 기존 TS 원자·결합·라벨 기하는 글꼴 엔진(P38b3)까지 현재 범위로 동결한다. 비용은 T3 맨 앞의 PR 3–4개다. 두 구현을 유지하는 대안에서는 새 객체 종류마다 두 번 구현하고 대조해야 해서 T8의 어림이 42–70이 아니라 50–80이다.
- T0에서 할 구조 정리: 거의 모든 기능이 고치는 큰 파일 5개(`apps/web/src/lib/document-contract.ts`, `crates/application/src/contract.rs`, `operations.rs`, `crates/domain/src/document.rs`, `crates/providers/src/file_format.rs`)를 관심사별로 나눈다. 세 곳(api, cli, conformance)에 반복된 조립 코드를 함수 하나로 모은다. 로드맵 HTML을 JSON에서 생성하고 둘의 일치를 검사한다.
- 미룬 것과 다시 여는 시점: 아직 엔진이 없는 DATA 로더(application 소스의 약 1/3)는 처음 읽는 엔진을 만들 때 별도 크레이트로 옮긴다(계획상 T7 시작). Rust DTO와 TS 검증기의 이중 정의는 P82에서 스키마 생성으로 다룬다. 통합 테스트 바이너리 수와 빌드 캐시는 P86에서 다룬다.

**확정한 결정**(PR #248의 세 항목, 2026-11-10, 이슈 #106에 기록)

- 동시 계산 슬롯을 시간 안에 얻지 못하면 `resource_limit`이 아니라 기존 `time_limit`으로 답한다.
- 서버 종료는 돌거나 기다리던 계산에 `cancelled`를 HTTP 200으로 전달한다.
- 동시 계산 수를 정하는 CLI 플래그나 환경 변수는 두지 않는다. 설정은 P87의 서버 설정에 속한다.

**이슈 정리**

- #249(화학·코덱 backlog)가 #92, #93, #97, #99와 #104의 화학 항목을 대신한다. #104의 목록·잠금 항목은 #106에 있다.
- #250(입체 backlog)이 #108, #110, #113, #125, #127을 대신한다. 이 문서와 CONTRACT.md의 열린 항목 포인터는 #250으로 바꿨다. 과거 절에 남은 이전 번호는 당시 기록이다.
- #143(contract-smoke의 sleep 기반 동기화)은 계획 없음으로 닫았다.
- 열린 이슈는 #106, #249, #250 셋이다.

**바로잡은 기록**

- SMILES 이중결합 방향 `/`·`\`는 이미 읽고(#221) 쓴다(#224). 고리 닫기 숫자나 방향족 결합에 붙은 표시만 `directional_bond_unsupported`로 거절한다. 로드맵 P21 메모, P29의 범위 문장, 아래 "다음 구현 단위 제안"이 이를 남은 작업으로 적고 있어 고쳤다. 앞선 트랙 제안은 이 작업(P21의 후속)을 T1에 넣어 16–29로 어림했는데, 그 항목이 빠져 T1은 14–26이다.
- 로드맵 P38 메모의 P38b1 PR 번호를 #230에서 #232로 고쳤다.

## 웹 리더의 알 수 없는 필드 처리 (#129)

PR #237(브랜치 `fix/i129-readers-ignore-unknown`)로 2026-11-09에 병합됐다. 아래는 그 PR을 쓸 때의 기록이다.

**범위**

- 서버 응답을 읽는 웹 리더는 계약 1 안에서 알 수 없는 필드를 무시한다(CONTRACT "Version transitions"). 알 수 없는 kind, 잘못된 타입이나 값, 빠진 필수 필드, 그래프에 맞지 않는 레코드는 여전히 응답 전체를 호환되지 않는 것으로 거부한다.
- 다른 변형의 알려진 필드는 거부하지 않고 무시한다. 예: 파동·교차 표시의 `narrow`, 알 수 없는 중심의 `turn`, 추론된 수소 상태의 `count`.
- 설정 리더는 모드(`closed`·`open`)를 받는다. 응답 리더는 `open`이고 클립보드용 `isDocumentSettings`만 `closed`다. 클립보드 구성 확인(`scene-clipboard-contract.ts`)은 응답에서 닫힌 형식에 있는 필드만 골라 비교한다: 복사의 설정과 그래픽 점, 붙여넣기의 붙은 객체와 `mapping` 응답, 잘라내기의 선택 집합. 이중결합 일치 비교는 모든 필드를 나열하는 `bondsAgree`로 하며 저장 레코드의 모르는 키는 무시한다. 캡션·조각 실행의 알려진 필드 목록은 `satisfies Required<...>`로 타입이 바뀌면 컴파일이 깨진다.
- 요청 쪽: 응답 객체를 복사해 되돌려 보내던 빌더는 이제 알려진 필드만 보낸다. 서비스의 요청 DTO가 알 수 없는 필드를 거부하기 때문이다. 대상은 `setQueryNegated`, 그래픽 끝점 이동, 캡션과 조각 표시 실행, `remove_reference`, 스타일 설정과 환경설정 쓰기다.

**그대로 엄격한 것**

- 닫힌 네이티브 형식은 알 수 없는 키를 거부한다. 클립보드와 템플릿 파일의 `chemifree.clipboard` 버전 1(P33a), 네이티브 그래픽 하위 트리 클립보드(P33e)가 여기에 해당한다. 서비스가 역직렬화에서 막고, 페이지도 P33a의 최상위 키와 P33e 페이로드의 키(설정 포함)를 닫힌 리더로 확인한다.
- CIP `stored` 레코드와 `chem.stereo`의 `stored` 항목은 스냅샷의 자기 레코드와 키별로 같아야 한다(동일성 검사). 이 레코드 안의 알 수 없는 필드는 무시되지 않고 응답을 거부한다.
- 알 수 없는 kind, 잘못된 값, 빠진 필수 필드는 그대로 거부한다.

**보류와 미측정**

- 브라우저 스모크는 이 변경에 대해 돌리지 않았다. `remove_reference`에는 브라우저 흐름이 없다. 캡션과 조각 표시 흐름은 빌더를 실제 폼으로 지나가게 하지만 알 수 없는 필드가 든 응답을 보내지 않으므로, 그 필드가 빠지는지는 증명하지 않는다.
- 편집기가 표시의 `narrow` 끝을 읽는 곳(`editor/geometry.ts`, `editor/mark-gestures.ts`, `editor/stereo-status.ts`)은 이제 종류가 쐐기·해시일 때만 읽는다. 파동·교차 표시가 `narrow`를 달고 와도 편집기는 그 필드를 쓰지 않는다.
- 변경 감지용 `JSON.stringify` 비교(`atom-edits.ts`, `mark-gestures.ts`, 스플라인·다각형·이미지·그래픽 점 폼)는 모르는 키가 있으면 같은 값에 대해 불필요한 요청을 한 번 더 보낼 뿐이어서 그대로 두었다.
- 이 변경에서 추가한 테스트 중 실제 서비스에 알 수 없는 필드를 보내는 것은 없다.
- 전체 `npm run check` 결과는 리드가 PR 댓글에 기록한다.
- 샌드박스에서는 `scripts/web-client-check.mjs`를 끝까지 돌릴 수 없다(읽기 전용 바인드).

**검증**

- 테스트 목록, 변이 기록, 결정은 `docs/verification/i129-reader-tolerance.md`에 있다. 그 수치는 테스트 에이전트가 같은 변경에서 기록한 것이며, 이 문서를 쓰면서 다시 돌리지 않았다.

## chem.cip 시간 제한 (검증 기록 `docs/verification/p26-cip-time-limit.md`)

상태는 `in_progress`다. P26 전체는 완료가 아니며 규칙 4a–5, 의사비대칭 r/s, 헤테로방향족은 그대로 남아 있다. 이 절은 `chem.cip`의 시간 제한과 취소만 다룬다. 이슈 #127은 #250으로 통합해 닫았다: 시간 제한과 사용 노드 수 보고(`resource_limit`의 `details.nodes_used`)는 해결되었고 조밀한 그래프의 하한 노드 상한이 남았다(#250).

**범위**

- `chem.cip`이 선택 정수 매개변수 `time_limit_ms`를 받는다. 기본값(5초)과 최대(8초)는 `chem.aromaticity_convert`(P41)와 같은 `ComputeLimits`에서 온다. 호스트가 바꿀 수 있고, 1시간을 넘는 설정은 1시간으로 낮춘다. 계산은 `chem.aromaticity_convert`와 같은 동시 실행 상한(P41, 아래)을 공유하며, 슬롯 대기도 이 시한에 포함된다.
- 요청 하나에 시한 하나를 둔다. 스캔, 중심, 결합이 같은 시한을 나눠 쓴다.
- 최대보다 큰 값은 `invalid_request`(`path` `parameters.time_limit_ms`, `details.maximum_ms`, `model_id` `chemifree-cip-1`)다. 이 검사는 문서를 읽기 전에 한다.
- 시계가 멈추면 `outcome` `error`, 진단 `time_limit`(`details: { limit_ms }`만, 경과 시간 없음), `result` 없음. 부분 결과는 없다.
- 호스트 취소는 여전히 `cancelled`이며 취소 연산은 없다. 취소는 지난 시한보다 우선한다.
- `chem.cip`은 읽기 전용이고 응답을 재생하지 않으므로 convert의 revision 충돌·재생 규칙은 적용되지 않는다.
- 웹은 `time_limit_ms`를 보내지 않고 `scope: "stored"`만 요청한다. 서버 기본 5초가 먼저 끝내고, 웹 클라이언트는 자체 10초 뒤 연결을 끊는다(서버는 취소).

**행동 변화**

- `time_limit_ms`가 없는 `chem.cip` 요청도 이제 5초 시한을 받는다. 이전에는 시계가 없었다.
- 모델 id `chemifree-cip-1`, 노드 상한(항목당 20,000, 요청당 2,000,000), 레이블은 그대로다.

**보류와 미측정**

- 조밀한 그래프의 하한 노드 상한: 모델 개정이 필요해 보류(이슈 #250, 이전 #127).
- `resource_limit`의 사용 노드 수 보고: 해결되었다. 도메인 `Stop::RequestLimit`이 `used`를 싣고 응답이 `details.nodes_used`를 보고한다(단계별 값이며 요청 전체 합이 아니다. CONTRACT 참조).
- 체크포인트 사이의 가장 긴 간격: 측정하지 않았다.
- 릴리스 빌드에서 12–17초 circulant 사례(이슈 #250, 이전 #127)의 시간: 측정하지 않았다(디버그 빌드 비용일 수 있다).
- 웹의 `stereogenic` 요청은 없고, 웹 변경은 주석뿐이다.

**검증**

- PR #234는 병합했다(병합 커밋 `012b092a`, main CI 성공). PR CI의 check와 browser가 모두 통과했다(head `07abfc00`).
- `npm run check`: 첫 푸시의 마지막 코드 수정 뒤 샌드박스에서 끝까지 실행했다(cargo 테스트 2436개 통과, 2개 건너뜀). 리뷰 라운드 뒤 두 번째 전체 실행이 종료 코드 0으로 끝났다: cargo 테스트 2439개 통과(2개 건너뜀), 클라이언트 테스트 실패 0, 적합성 118/118(`compute-time-limit-refused`의 해시는 적합성 보고서를 다시 기록해 바뀌었다), traceability 검사 통과. 웹 빌드는 `npm run check` 안에서 돌았다.
- 리뷰: Codex 2건(모두 P2)은 모두 수정했다. 독립 리뷰 9건 중 5건(#1–#4, #7)은 수정했고, #5와 #6은 수용해 기록했으며, #8과 #9는 바꾸지 않았다. 기록은 PR #234 댓글("Review record")에 있다. 리뷰 라운드 변경(체크포인트, 제한 해석 공용 함수 `Application::start_time_limit`, 테스트)은 두 번째 전체 실행으로 검증했다.
- 행동 변화(`time_limit_ms`가 없는 요청에 5초 기본 시계)는 병합 전 소유자가 승인했다.
- 브라우저 스모크 검사는 로컬에서 돌리지 않았고, PR CI의 browser 단계가 실행해 통과했다.

## 웹 SVG 다운로드 패널

상태는 `partial`이다. 서버 변경 없이 웹 편집기에 'SVG drawing export' 패널을 더했다. 일반 SVG 출력이라는 주장은 없고, P38은 `in_progress`, RENDER-01은 partial이다.

**범위**

- 패널은 CDXML·CDX 패널 옆에 놓인다. 'Preview SVG drawing'이 `document.export`(`format: "svg"`)로 파일을 준비하고 손실을 보인다. 동의가 필요하면 손실 목록과 'Accept these losses and preview SVG'를 보이고, 'Download SVG'가 `chemifree.svg`(`image/svg+xml`)를 내려받는다.
- 클라이언트 `DocumentClient.exportSvg`가 닫힌 결과 모양(`content`, `media_type`, 유한하고 음수 아닌 `view_box`, `font_table`, `model`, 스냅샷 id·revision)을 엄격히 읽고 알 수 없는 필드는 무시한다. 모델 id와 글자 너비 표 id는 고정하지 않는다.
- 동의·낡은 문서·다운로드 재확인 논리는 새 훅 `useConsentedExport`로 옮겨 CDXML·CDX 패널과 SVG 패널이 함께 쓴다. 편집기의 낡은 문서 보호는 `exportInterchange`와 `exportSvg`가 한 도우미를 쓴다.

**그리지 않는 것·하지 않는 것**: SVG 미리보기 그림, 클립보드 복사, 데스크톱 제어. 패널 문구는 그림이며 상호 교환 파일이 아니고 글꼴을 포함하지 않는다고 밝힌다.

**결정**: 패널 문구에 `stereo_mark`·`query_label_truncated` 동의 손실을 따로 적지 않았다(목록은 전부가 아니며 동의 화면이 실제 손실을 보인다).

**검증** (기록 `docs/verification/web-svg-export.md`)

## P38b2 SVG 캡션 export

상태는 `partial`이다. P38b2는 bounded SVG drawing export에 캡션을 더한다. 일반 SVG 출력이라는 주장은 없다. P38은 `in_progress`이고 RENDER-01은 partial이며, 둘 다 완료가 아니다.

**범위**

- 모든 문자가 그릴 집합에 든 캡션은 `<text>` 하나와 런마다 `<tspan>` 하나로 그린다. 집합은 인쇄 가능한 ASCII, 라틴-1(U+00AD 제외), 그리스 대문자와 소문자, 그리고 U+2013·2014·2026·2032·2033·2190·2192·21CC·2212다.
- 정렬은 `text-anchor`(start·middle·end)로, 첨자는 상대 `dy`로 쓴다. 런마다 글꼴 계열(일반 키워드), 크기, 굵기, 기울임, 채움 색을 싣는다. 외곽선은 크기의 1/16 선이며 그림자는 1 pt 오른쪽·아래의 복사본(불투명도 0.35)이다.
- 보기 상자는 기존 글자 너비 표(`chemifree-label-advance-1`)로 캡션의 예약 상자를 계산해 포함한다. 위 1.0 em, 아래 0.4 em, 외곽선 절반, 그림자 +1 pt, 여백 2 pt다. 예약 상자는 모델이며 뷰어 글꼴이 더 넓으면 글자가 상자를 넘을 수 있다.
- 손실 표는 17행이다. `caption`은 집합 밖 문자가 든 캡션(전혀 그리지 않음)만, 새 `caption_underline`은 그린 캡션의 밑줄만 보고한다. 둘 다 동의 손실이다.
- 모델 id는 `chemifree-svg-3`이고 글자 너비 표 id는 그대로다.

**그리지 않는 것**

- 밑줄, 집합 밖 문자(이모지, CJK, 결합 문자, 오른쪽에서 왼쪽 문자 등)가 든 캡션, 글꼴 임베딩과 글리프 외곽선(P38b3, 열린 미배정 제안), 클리핑, 레이어, `render.scene`. (웹 다운로드 UI는 아래 절에서 더했다.)

**결정**

- 저장된 캡션 색은 그린다. 기존 규칙 '모든 잉크는 검정'의 예외이며 CONTRACT에 적었다. 색이 없으면 `#000000`이다.
- 그리는 문자를 집합으로 제한한 이유는 셰이핑·결합·양방향 처리가 필요 없는 문자만 일반 글꼴로 안전하게 놓을 수 있기 때문이다. 집합 밖 문자가 하나라도 있으면 캡션 전체를 그리지 않는다.
- Rust와 TS는 코드를 공유하지 않는다. 웹의 런 규칙은 `apps/web/src/editor/caption-style.ts`로 옮기고(동작 불변), `scripts/svg-parity-client-check.mjs`가 Rust 레이아웃과 비교한다.

**검증** (기록 `docs/verification/p38b2-svg-captions.md`)


## P38b1 SVG 장면 그래픽·이미지 export

상태는 `partial`이다. P38b1은 bounded SVG drawing export(P38a)에 장면 그래픽과 PNG 이미지를 더한다. 일반 SVG 출력이라는 주장은 없다. P38은 `in_progress`이고 RENDER-01은 partial이며, 둘 다 완료가 아니다.

**범위**

- 장면 그래픽 여섯 종(선, 사각형, 타원, 화살표, 다각형, 큐빅 스플라인)을 그린다. 그래픽마다 선 굵기를 따로 둘 수 있고, 없으면 문서 선 굵기를 쓴다.
- PNG 이미지는 저장된 바이트의 base64를 그대로 넣고, 원점과 pt 크기의 사각형에 맞춰 늘려 그린다.
- 그리는 순서는 장면 객체 순서다. 그래픽과 이미지는 원자·결합과 섞여 그 객체가 놓인 자리에 그려진다.
- 보기 상자(view box)는 그래픽의 잉크와 이미지 사각형을 포함한다.
- 손실 표는 16행이다. P38a의 18행에서 그래픽과 이미지 행이 빠졌다.
- 모델 id는 `chemifree-svg-2`였다(P38b2에서 `chemifree-svg-3`).
- 웹의 그래픽 기하를 `apps/web/src/editor/graphic-marks.ts`로 옮긴다. 동작을 바꾸지 않는 리팩터링이며, `scripts/svg-parity-client-check.mjs`가 Rust 레이아웃과 TS 기하(그래픽 표시, 이미지 모서리, 그리는 순서)를 비교한다.

**그리지 않는 것**

- 캡션: P38b2에서 그릴 수 있는 문자의 캡션을 그린다(위 P38b2 절 참조).
- 클리핑, 레이어, 이미지 회전, `render.scene`. 웹 다운로드 UI는 P38b2 뒤 절에서 더했다.
- P38a 절의 '그리지 않거나 다르게 그리는 것' 목록에서 '캡션, 그래픽, 이미지' 항목은 이제 캡션만 해당한다.

**결정**

- Rust와 TS는 코드를 공유하지 않는다(P38a가 WASM과 JS 런타임을 거절했다). 그래픽 규칙은 Rust로 옮기고, 웹 `SceneGraphic`은 `graphicMarks`가 돌려주는 기하를 읽는다. 이 리팩터링은 웹 캔버스 코드를 건드린다.
- 마크업: 그래픽마다 `<g>` 하나로 묶고 요소를 한 줄씩 쓴다. 이미지는 그룹 없이 한 줄이며 `xlink:href`를 쓴다(루트가 `version="1.1"`이므로). `xmlns:xlink`는 그림에 이미지가 있을 때만 선언한다.
- 레이아웃: `DrawingLayout`에 그리는 순서 목록 `objects`를 더해 패리티 검사의 기준으로 쓴다. 이미지 항목은 좌표만 담고 바이트는 쓸 때 복사한다. 기하는 반올림 없이 두고 쓸 때만 반올림한다.
- 숫자: P38a와 같은 `writer::number`(소수 둘째 자리, JS `Math.round` 의미)를 쓴다. 선 굵기도 같은 방식으로 반올림하며, 이는 P38a에서 받아들인 차이다.
- 이미지 크기: 새 한도를 두지 않고 거절하지 않는다. 기존 입력 한도(PNG 원본 128 KiB, 이미지당 1,048,576 px, 장면 전체 4,194,304 px(출현마다 센다), 현재 문서 가변 내용 48 MiB)가 이미 묶는다. 48 MiB에 가까운 응답의 HTTP·CLI 처리는 확인하지 않았다.
- 보기 상자: 그래픽의 잉크 상자는 표시 기하의 모든 점(큐빅은 제어점 포함)을 감싸고 선 굵기의 절반만큼 키운다. 이미지는 사각형 그대로다.
- 손실: 그래픽과 이미지 행을 지웠다. 장면 그룹과 장면 참조는 그리지 않으므로 동의 없는 손실로 남고, 캡션은 동의 손실로 남는다. 그래픽과 이미지만 동의 손실이던 문서는 이제 동의 없이 내보내며 `accepted_losses`는 무시된다.
- 모델 id: 마크업과 기하가 바뀌므로 `chemifree-svg-1`에서 `chemifree-svg-2`로 올렸다. 동의 다이제스트에는 모델 id가 들어가지 않으며, 그래픽과 이미지가 없는 그림의 마크업은 바꾸지 않도록 설계했다.
- 정정: 앞선 설계 초안은 원자 없이 그래픽이나 이미지만 있는 문서가 손실이 없어 `ok`가 된다고 적었다. 이 주장은 틀렸다. outcome은 손실이 하나라도 있으면 `partial`이다. 제목, 선택, 장면 참조, 장면 그룹은 동의 없이 보고되는 손실이므로, 이들이 있으면 원자가 없어도 `partial`이다. `ok`는 손실이 전혀 없을 때만이다.

**검증** (기록 `docs/verification/p38b1-svg-scene-objects.md`)

- PR #232는 병합했다(병합 커밋 `a8804bf3`, main CI 성공). 병합 전 `npm run check`가 끝까지 통과했다: cargo 테스트 2429개 통과(2개 건너뜀), 클라이언트 테스트 762개, 적합성 118/118, 추적 검사 ok. 그래픽·이미지 브라우저 검사 7종도 통과했다.
- 리뷰: Codex 1건(그래픽 잉크 상자를 서식화된 값 기준으로 계산)과 독립 리뷰 8건을 모두 처리하거나 근거와 함께 기록했다(PR #232 댓글).
- PR CI의 브라우저 단계가 한 번 실패했으나 이 변경과 무관한 대상 문서 초안 자동 저장 경쟁이었고(이슈 #233), 같은 헤드의 다음 실행은 통과했다.
- 로컬에서 돌리지 않은 것: 뷰어에서의 픽셀 비교, 이미지 한도 근처의 매우 큰 응답.

## P38a SVG 도면 export

상태는 `partial`이다. P38a2는 P38a1 렌더러 코어(PR #225, 병합 커밋 `5fefd05d`)를 `document.export`(`format: "svg"`, HTTP·CLI·연산 계약 1)에 연결한다. 이것은 bounded SVG drawing export(P38a)다. 일반 SVG 출력이나 브라우저 캔버스와 같은 그림이라는 주장은 없다. P38은 `in_progress`이고 RENDER-01은 partial이며, 둘 다 완료가 아니다.

**범위**

- 요청 `{ format: "svg", document_id, accepted_losses? }`(`accepted_losses`는 손실 다이제스트 문자열)는 캡처한 스냅샷을 SVG 텍스트로 돌려준다. 결과는 `content`, `media_type`(`image/svg+xml`), `view_box`, `font_table`, `snapshot`이다. 문서, 이력, dirty 상태는 바뀌지 않는다.
- 원자, 결합, 라벨(원소 또는 질의 기호, H 개수, 전하, 동위원소), 7개 결합 차수 전부, 쐐기·해시·물결 결합을 그린다. 모든 인스턴스를 그린다. 검은색 고정, 투명 배경, pt 단위다.
- 원자가 있으면 outcome은 `partial`이다. 화학 그래프는 ID와 상태를 포함해 그림으로만 나가므로 `chemical_graph` 손실이 생긴다. 빈 문서는 0×0 SVG와 `ok`다.
- SVG 가져오기는 `unsupported_format`으로 거절한다. 웹 패널은 아래 절의 'SVG drawing export' 하나이고 `render.scene`은 여전히 `operation_not_implemented`다.

**그리지 않거나 다르게 그리는 것**

시각 특성과 입체 설정은 `accepted_losses` 동의가 필요하다. 제목, 선택, 장면 참조, 장면 그룹은 동의 없이 손실로만 보고한다.

- 라디칼 점과 부착점 표시
- 이중 결합이 아닌 결합의 교차 입체 표시와 결합 차수에 맞지 않는 입체 표시(일반 결합으로 그린다; 이중 결합의 교차 표시는 교차하는 두 선으로 그리므로 손실이 아니다)
- 입체 배치와 향상 입체 그룹
- 라벨 꾸밈 bold·italic·underline·outline·shadow(보통 글자로 그린다)
- 질의 라벨 목록이 3개를 넘는 경우(잘라서 "…"로 그린다)
- Et·fragment 축약 표시(전체 그래프로 그린다)
- 캡션, 그래픽, 이미지 (P38a 당시. 그래픽과 이미지는 P38b1에서, 그릴 수 있는 문자의 캡션은 P38b2에서 그린다. 위 절 참조)

**결정**

- 렌더러는 `crates/application`의 `svg` 모듈이 `DocumentView`를 받아 SVG 텍스트를 만드는 순수 함수다. I/O와 provider 트레이트가 없다.
- 글꼴은 문서 `label_font`의 일반 계열 키워드를 쓰고, 폭은 `label.ts`에서 옮긴 고정 표(`ADVANCE_TABLE_ID`)로 계산한다. 뷰어 글꼴이 더 넓으면 글자가 예약 상자를 넘을 수 있다.
- 여백은 4 pt(바깥쪽으로 0.01 단위 반올림)다. 수치는 JS `Math.round` 의미로 0.01 단위 반올림하고, ID와 데이터 속성은 출력하지 않는다.
- 동의는 손실 목록의 다이제스트에 묶인다. 편집으로 바뀌면 `loss_consent_changed`로 다시 요구한다. 새 오류 코드는 없다.
- 전용 CLI 하위 명령은 두지 않는다. 호출은 `operations`로만 한다.

검증: 마지막 수정 뒤 샌드박스에서 `npm run check` 종료 코드 0(cargo 테스트 2397 통과·0 실패, 적합성 117/117). 새 테스트의 변이 6개(알 수 없는 인자 허용, 동의 무시, 캡션 손실 제거, 교차 이중 결합 손실 보고, SVG import 허용, `chemical_graph` 동의 필수화)가 모두 테스트나 적합성 사례를 실패시켰다. 브라우저 검사와 뷰어에서의 시각 확인은 하지 않았다. 자세한 내용은 `docs/verification/p38a-svg-export.md`.

PR과 CI 링크: PR 본문과 리뷰 기록 댓글에 둔다.

**다음 단계 (P38b 후보; 순서와 범위는 사용자의 다음 요청이 정한다)**

1. 글자 셰이핑과 경계 엔진(측정 근거로 뷰어 글꼴 차이 줄이기)
2. 클리핑과 레이어
3. 집합 밖 문자의 캡션과 밑줄의 SVG 출력, 글꼴 임베딩과 글리프 외곽선(P38b3, 열린 미배정). 장면 그래픽과 이미지는 P38b1에서, 그릴 수 있는 문자의 캡션은 P38b2에서 그린다
4. 웹과 공유하는 렌더러와 `render.scene` 연결 여부

## P38a1 기록: renderer core (PR #225)

P38a1 renderer core (PR #225). `crates/application/src/svg.rs`는 `DocumentView`를 SVG 텍스트로 그리는 순수 Rust 코어다. 이 기록 시점에는 노출 경로(작업, CLI, HTTP, 적합성 사례, 손실 보고)가 없었고, 노출은 P38a2가 위 섹션대로 연결한다. web 기하·라벨과의 일치는 `scripts/svg-parity-client-check.mjs`와 고정 parity 자료가 검사한다. P38은 `in_progress`이며 완료가 아니다. 기록: [P38a1](verification/p38a1-svg-renderer.md).

## P36 현재 기준: P36a–k 병합 현황 (#204–#217 확인)

(당시 기록; 2026-12-12 P36은 `done`으로 닫혔다, 위 "P36 마감" 참조.) P36(그래픽)은 `in_progress`이며 완료가 아니다. 사용자가 2026-11-07 세션에서 **P36k PNG 이미지 이후 P36을 중단시켰다. 다음 범위는 사용자의 다음 요청이 정한다(상시 제약이 아니다).** 아래는 `gh pr view`와 `gh run list --branch main`으로 확인한 병합·main CI 사실이다. 슬라이스와 PR의 대응은 PR 제목과 기존 기록을 대조한 것이다. 이 표가 아래 각 P36 항목의 "대기/pending" 문구보다 우선하며, 그 문구는 작성 당시 기록으로 남긴다.

| slice | PR | 병합 커밋 | main CI run | 결과 |
| --- | --- | --- | --- | --- |
| P36a 두 점 편집 | #204 | `26962b6` | 42323974348 | success |
| P36b endpoint drag | #206 | `7601617` | 42325796411 | success |
| P36c 직접 생성 | #207 | `afe6410` | 42329036170 | **failure**(browser job). 이어서 #209(`dbc800b`, 수동 stereo 검사 보존, run 42331951046 success)가 병합됐다. #209 PR 본문은 #207 main browser 실패를 stereo 비교 단계로 적되 로그가 어떤 요청이 취소됐는지 확정하지 못해 인과를 가정하지 않는다. |
| P36d line width | #208 | `53e7437` | 42333431290 | success |
| P36e styled clipboard | #210 | `d1f257c` | 42335557133 | success |
| P36f 임의각 회전 | #211 | `d1920be` | 42337029831 | success |
| P36g First/Last | #212 | `6545af6` | 42339112423 | success |
| P36h ellipse | #213 | `698a364` | 42341200117 | success |
| P36i polygon | #214 | `d7e2b16` | 42343862092 | success |
| P36j cubic spline | #215 | `31e9328` | 42345870358 | success |
| P36k PNG 이미지 | #216 | `7bec5ea` | 42350215647 | **failure**(browser job, spline 취소 browser test 경합). 후속 #217(`4198438`)의 main run 42353217355는 success. |

- P36k #216은 2026-11-07 병합됐다. PR CI(run 42349141149, head `f69f8de`)는 check/browser 모두 성공이었으나, 병합 커밋의 main CI browser job이 "shape/tool/revision/service/document/escape changes discard drafts without creation" spline 취소 단계에서 실패했다. 로그는 어느 취소 case인지 식별하지 않았다.
- #217 "Wait for spline draft cancellation to render"는 제품 코드 변경 없이 렌더된 context와 preview 제거를 기다리고 case 이름을 진단에 붙이는 테스트 수정이다. PR 본문은 service-generation setter가 React commit 전에 반환할 수 있다는 관찰을 적지만 정확한 trigger는 미확인이라고 쓴다.
- #217 PR CI run 42351443496의 첫 시도는 browser job의 "Unicode caption form, canvas and native roundtrip" 단계(실패 로그: stage "independent shadows with measured glyph and underline ink", `scripts/web-caption-check.mjs:513:12`, `false !== true`; origin/main의 해당 줄은 `assert.equal(evidence.fits, true)`로 shadow ink fit 검사이며 alpha 픽셀 검사가 아니다)에서 실패했고, 같은 run을 재실행한 attempt 2가 성공했다. 추적 이슈는 [#220](https://github.com/EunhakChoi/chemifree/issues/220)이다. **이 첫 실패의 원인은 확정되지 않았다.** 재실행 성공과 최종 main 성공은 원인 설명이 아니며 추정 원인을 기록하지 않는다.
- 위 표의 main CI failure 두 건(#207, #216 병합 커밋) 이후 각각 후속 PR(#209, #217)이 병합됐고 현재 main(`4198438`)의 CI(run 42353217355)는 성공이다. 이는 P36 완료나 그래픽 요구사항 충족을 뜻하지 않는다.

## P36k embedded PNG 이미지 (#216 병합, main CI 실패 후 #217로 복구)

- 로컬 static/noninterlaced RGB/RGBA8 PNG를 명시 origin/positive size(pt)로 삽입한다. source128KiB, edge2048, image1,048,576px, current occurrence4,194,304px, unique history67,108,864px 정책이다. canonical base64·모든 chunkCRC·exact zlib·완전 decode·IEND/EOF를 검사하며 sRGB/gAMA/pHYs만 추가 허용한다. sRGB/gAMA 동시 존재 시 두 순서 모두 gAMA45455여야 한다. URL/OCR/chemical recognition은 없다.
- image는 immutable bytes+axis-aligned rectangle다. transparent pixels 포함 전체 rectangle hit/Fit/marquee/arrangement, aspect ratio 자유, move/group/order/ref/delete/geometry/Undo/persistence 경로를 쓴다. angle0 포함 rotation/reflection은 image_unsupported, image subtree Copy/Cut 준비는 image_clipboard_unsupported로 전체 거절한다. 외부 구조 export는 graph를 유지하고 scene rendering loss를 보고한다.
- native30 current/history/draft, old1–29 image 금지·future31, exact old byte archive와 shared48MiB/8MiB/physical64MiB 정책이다. 이미지 pixel 제한의 **이력 replay 우회 P2**가 독립 리뷰 `eb40cfa`에서 발견됐다. 원래 fix b6cd0e4는 rebase 후 `2c140fd116e99e386e12050e190296e74c407a4b`다. 공통 Content::validate에서 모든 restored/replayed state의 current pixel 한도를 검사하며, 4Mi current 뒤 5Mi undo-only/redo-only 상태를 정확한 파일 bytes 보존과 함께 거절하는 회귀를 추가했다.
- 문서 agent가 `/tmp/chemifree-work/p36k-rust-final.log`, `p36k-web-gate.log`, `p36k-web-browser-3.log`, `p36k-image-final.log`, `p36k-ts-skill-gate.log`를 직접 읽었다. Rust clippy/집중73건·6 mutations 검출·복원 image/provider23건, web lint/typecheck/client/build, image·order·clipboard integration·endpoint·creation·general browsers, web3 mutations 검출·복원 client7/7 및 최종 image browser가 로그상 통과했다. TS helper lint/types PASS이나 formatter는 ENOTCACHED로 실패(exit1)하여 통과 주장이 없다. 추가 직접 확인한 `p36k-image-history-repro.log`는 수정 전 회귀1건 실패(exit101), `p36k-image-history-fix.log`는 수정 후 clippy/집중52건 통과(exit0)다. P2는 수정·회귀 근거로 addressed이며 독립 리뷰 무지적/새 승인으로 바꾸지 않는다. 부모가 원격 PR #216에 기록한 Codex review는 `5ea2107b023ea1b99858b0b17ab53d8efac97a77` 대상으로 findings 없이 완료됐다. [P36k 기록](verification/p36k-embedded-image.md).
- 병합 결과(PR/GitHub 직접 확인): #216은 `7bec5ea`로 병합됐다. 병합 전 PR 본문은 로컬 full isolated check가 두 부분으로 통과(첫 실행이 오래된 future-version 계약 assertion 2건을 드러내 수정)했다고 기록하며, PR CI run 42349141149(head `f69f8de`)는 check/browser 성공이다. 그러나 병합 커밋의 main CI run 42350215647은 browser job spline 취소 browser test에서 실패했고 #217(`4198438`) 이후 run 42353217355가 성공했다. 상세는 위 표와 P36k 기록의 마감 기록을 따른다.
- 리뷰 처분: 독립 fresh-context 리뷰의 P2는 위와 같이 수정·회귀로 처리됐다. 그러나 head `f69f8de`에 대한 두 번째 Codex 리뷰(2026-11-07 07:00 UTC)는 `structure-canvas.tsx` 인라인 P2 1건을 남겼다. label shadow가 켜진 상태에서 molecule instance보다 앞에 정렬된 이미지가 전역 chemical-shadow 그룹 뒤에 그려져, 겹치는 불투명 이미지가 instance의 shadow를 덮고 foreground는 이미지 위에 그려진다는 지적이다. 이 thread는 병합 시점에 unresolved이고 답글·수정 처분 기록이 PR에 없다. `5ea2107`부터 `f69f8de`까지 변경은 문서와 `scripts/contract-smoke.mjs`뿐이며, 병합된 main 소스도 shadow 그룹을 scene objects보다 먼저 그린다(소스 대조, 렌더 실행 없음). 따라서 **이 P2는 known limitation이며 [#219](https://github.com/EunhakChoi/chemifree/issues/219)에서 추적한다.** 이후 #219에서 chemical label shadow를 연속된 instance 구간(run)마다 그리도록 고쳐 해소했다.
- P36은 in_progress다. 사용자가 2026-11-07 세션에서 P36k 이미지 이후 P36을 중단시켰고 이미지는 병합됐다. 다음 범위는 사용자의 다음 요청이 정한다(상시 제약이 아니다). 그래픽 행을 done으로 올리지 않는다.

## P36j single open cubic spline 후보 (#215 병합·main CI 성공; 아래는 당시 기록)

- 정확히 P0,C1,C2,P3 순서의 open stroke-only cubic1개다. P0/P3 endpoints·C1/C2 explicit controls이며 interpolation/fit/closing point를 추론하지 않는다. finite±100000pt·repeated/degenerate 그대로, SVG M…C…·fill/head/close 없음이다. single4/open profile은 공개 명세의 일반 spline이 아닌 Chemifree bounded 선택이다.
- Fit/marquee/arrangement/transform pivot은 네 defining points AABB를 쓴다. conservative centerline box이지 실제 curve extrema/ink bounds가 아니며 controls가 곡선 밖이면 더 넓다. hit는 실제 path stroke다. 모든4점 move/임의각/reflection은 가능하지만 ellipse/rectangle mixed refusal는 남고 graph/stereo/shape/width/IDs/group/order/refs를 보존한다.
- add_spline(points4,parent?,index?)/update_spline_points(object,points4)는 별도이고 public add width는 상속이다. old shapes exact2/polygon3–64 유지, command mixing은 graphic_command_mismatch·stored count는 graphic_geometry_invalid·typed wrong array는 invalid_request다. shared atomic/no-op/replay/Undo를 쓴다.
- Graphic Spline4클릭 local draft→explicit Finish page-root1개; fifth click 무시·Remove last/Cancel, numeric8coords 전체 Apply. doc/revision/tool/shape/observed-generation 및 Escape/window cancel은 draft 폐기. 첫 click context/Finish copied points를 queue에서 검증하고 reconciled restart unknown create를 새 process에 자동 replay하지 않는다. edit도 기존 no-replay guard다. persisted recovery draft/control drag/curve tangent handles는 아니다.
- native29 old1–28 current/history-only spline 금지·retention 전 cardinality 검사, polygon28/ellipse27/width26 strict·exact old doc/draft archives·future30 유지. spline640=256+96*4/current-history-only shared48MiB/8MiB·physical64MiB/older undo trim. overbudget changed polygon 우선 polygon_persistence_limit, 아니면 changed spline spline_persistence_limit, 아니면 기존 caption_persistence_limit; spline 존재만으로 caption 코드 변경 안 함.
- clipboard selectedforest spline6>polygon5>ellipse4>explicit3>inherit2, nullable width3–6필수/2금지·old2–5 spline금지·future7. v6 old-shape input 후 recopy canonical2–5 가능; oldconsumer/downgrade/curve approximation 미지원. graph1/settings/ref/Cut/limits/fresh IDs/offset 유지, scientific graph 불변·export scene_object rendering loss다.
- P36 in_progress; source/authored tests와 Rust 실행자 p36j-rust-final.log를 읽었다. clippy/집중71건·5 mutations 검출·복원후 재검사 통과가 기록됐으며 문서 agent 실행은 아니다. web/full/양 리뷰/CI는 pending. 기존 P36a–i no-curves/native/clipboard는 당시 범위이며 과거 pass를 P36j로 쓰지 않는다. multi-segment/closed/quadratic/arc/fill/heads/tight extrema/handle drag/scale-skew/snap/images/clip/layers/scientific symbols 미구현. [P36j 기록](verification/p36j-spline.md).

## P36i closed stroke-only polygon 후보 (#214 병합·main CI 성공; 아래는 당시 기록)

- ordered3–64 vertices의 closed stroke-only scene graphic이다. finite·inclusive±100000pt, 반복/collinear/self-crossing/coincident/zero-area·마지막 first 반복을 그대로 보존하며 implicit last→first edge 외 점을 합성하지 않는다.64는 공개 명세가 아닌 Chemifree 내부 budget 선택이다. chemistry/regular polygon/area/winding 의미는 없다.
- add_polygon(vertices,parent?,index?)와 update_polygon_vertices(object,vertices)는 별도 명령이다. public add는 width 상속으로 시작한다. 기존 line/arrow/rectangle/ellipse는 exact2를 유지하며 old command/polygon command 혼용은 graphic_command_mismatch, 잘못된 점 개수는 graphic_geometry_invalid다. 전체 atomic/no-op/replay/history·ID/shape/width/parent/refs·graph/stereo 보존을 공유한다. polygon 자유각 변환은 모든 vertex를 방문하나 ellipse/rectangle 제한은 남는다.
- Graphic Polygon 클릭은 local draft만 늘리고 explicit Finish가 page-root add_polygon1개를 쓴다.64에서 자동 종료하지 않으며 Remove last/Cancel이 있다. document/revision/tool/shape/observed-service 변경과 Escape/window cancel은 draft를 폐기한다. Finish는 첫 click revision·복사 vertices·service를 큐에서 검증하고 restart의 unknown create를 새 프로세스에 자동 replay하지 않는다. numeric vertex-list Apply는 전체 교체·invalid/IME/stale/no-op guard이며 polygon endpoint/vertex drag handles는 없다.
- native28 current/history/draft; v1–27 polygon/history-only 금지·retention 전 shape cardinality 검사, ellipse27+/width26+ strict와 old exact-byte archive·future29 refusal 유지. polygon/current/history-only가 shared48MiB current/8MiB undo 예산을 켜고256+96/vertex를 예약한다. 최신 edit 단독 초과는 원자 거절, 오래된 undo는 byte/count 한도로 trim한다. polygon-bearing overflow는 polygon_persistence_limit이나 caption-only overflow는 기존 caption_persistence_limit을 유지한다.
- copied polygon forest→clipboard5(모든 graphic nullable width 필수), 없으면 ellipse4/explicit3/inherit2. v2–4 polygon 금지, v2 width 금지·v3–5 필수, v5 old-shape 입력은 허용하되 recopy는 실제 내용으로 canonical2/3/4다. old consumer 호환/silent downgrade 없음. graph v1·settings-match·64KiB/500command·refs/Cut/freshID/offset 경계 유지. export는 graph 유지+scene_object rendering loss다.
- P36은 in_progress다. 현재 source/authored checks만 대조했으며 Rust/web final/full·양 리뷰/CI 결과는 확인 전 pending이다. 기존 P36a–h shape/native/clipboard·배송 대기는 각 당시 기록으로 구분하고 P36h 결과를 P36i 통과로 쓰지 않는다. fill/open path/curves/vertex drag/snap/scale/skew/images/clip/layers/scientific graphics는 미구현이다. [P36i 기록](verification/p36i-polygon.md).

## P36h axis-aligned ellipse 후보 (#213 병합·main CI 성공; 아래는 당시 기록)

- Ellipse는 정확히 두 opposite bounding-box corners로 저장하고 순서를 보존한다. finite·inclusive±100000 pt, reversed/coincident/zero-axis도 허용한다. stroke-only이며 zero-axis는 실제 획·hit stroke가 보이지 않아 Scene 선택과 numeric corner form을 쓴다. distinct corners의 기존 handle은 bounding corners를 편집한다.
- Graphic 명시 shape·Scene Add·기존 preview/release/page-root 생성·취소/pan/zoom/stale/service 정책을 재사용한다. move/reflection/exact quarter-turn은 가능하지만 일반 각도는 circle/degenerate/group descendant도 transform_ellipse_unsupported로 mixed transaction 전체 거절한다. graph/stored stereo/width/IDs/refs는 보존한다.
- native27 current/history/draft가 ellipse를 허용한다. v1–26 header는 history-only도 거절하며 width는 v26+ 필수 nullable·v1–25 금지/상속 migration을 유지한다. read-only migration·첫 overwrite/recovery exact-byte archives·future28 untouched refusal를 유지한다.
- 복사 forest에 ellipse가 있으면 상속만 있어도 clipboard v4이고 모든 graphic width가 nullable 필수다. 없으면 기존 canonical v2/v3, v2/3 ellipse 금지·v2 width 금지·v3/4 width 필수다. v4 old-shape/all-null 입력은 허용하되 recopy는 실제 내용으로 v2/v3를 선택한다. old reader 호환·silent downgrade를 주장하지 않는다. graph clipboard v1/settings-match/byte·command/ref/Cut 경계는 그대로다.
- 공개 명세의 ellipse 열거·넓은 R12/R15 범위 중 두-corner stroke-only profile이며 fill/곡선/자유 회전/새 resize·layer·image·scientific symbols·external ellipse roundtrip은 없다. graph export는 scene_object rendering loss를 보고한다. P36은 in_progress이며 source/authored tests 대조만 했고 대상/full/browser/양 리뷰/CI는 근거 인계 전 pending이다. [P36h 기록](verification/p36h-ellipse.md).
- 아래 P36a–g no-new-shape/no-schema/native25/26 설명과 당시 검사·배송 대기는 각 slice의 역사적 기록이다. P36h의 현재 변경은 이 항목과 CONTRACT를 따르며 과거 실행 결과를 P36h 성공으로 읽지 않는다.

## P36g same-parent First/Last 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #212(`6545af6`)로 병합됐고 main CI run 42339112423 success이다(위 P36 현재 기준 표).

- Scene First/Last는 selected scene object 정확히1개를 같은 parent의 처음/마지막으로 옮겨 Earlier/Later 반복을 줄인다. 전체 selected ID가1개일 필요는 없고 valid atom/bond IDs 동시 선택은 history에 보존하되 reorder하지 않는다. graph-only·복수 scene object·ancestor+descendant 동시 선택은 boundary action이 없다.
- root는 page roots, child는 기존 group children 안에서 이동한다. group은 subtree 전체로 이동하며 내부 child order·geometry/shape/width/style·graph/placement/stereo·IDs/refs/containment는 그대로다. 별도 layer/global z-index·reparent 기능은 아니다.
- press document/object/parent와 First/Last 의도는 capture하지만 revision·siblings·geometry는 freeze하지 않는다. 큐에서 same doc/object/parent와 membership를 검증하고 최신 siblings의0 또는 len−1로 기존 reorder1개를 제출한다. 앞선 append/reorder가 index를 바꾸며 뒤 live selection은 target을 바꾸지 않는다. 이미 boundary/singleton이면 no-op, 삭제/다른 문서/parent 변경/소실이면 lapse하고 새 parent를 따라가지 않는다.
- 기존 선택 history·원자성/Undo/replay/save와 공통 mutation/restart 정책을 쓰며 특별 service capture/no-replay는 없다. API/catalog/native26/provider 불변, multi-object boundary/layer controls/scientific 의미는 추가하지 않는다. P36은 `in_progress`; browser/full/양 리뷰/CI pending이고 선행 P36f #211은 open이며 merge를 단정하지 않는다. source/test 대조만 수행했다. [P36g 기록](verification/p36g-scene-order.md).

## P36f finite arbitrary-angle UI 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #211(`d1920be`)로 병합됐고 main CI run 42337029831 success이다(위 P36 현재 기준 표).

- 기존 transform_selection 위에 Scene Rotate selected geometry form을 추가한다. finite decimal/scientific angle을 별도 magnitude cap 없이 받고 raw degrees를 보낸다. positive clockwise·negative counterclockwise·modulo360/quarter-turn/trig는 기존 domain 정책이다. full-turn UI identity는 무전송, invalid/empty/IME는 차단하며 문서 전환은 draft를 reset한다.
- document ID·raw selected IDs·active placement·angle을 제출 때 capture하되 revision/pivot은 freeze하지 않는다. 큐에서 최신 geometry의 union-bounds center를 계산하고 최신 revision으로 제출한다. 앞선 move는 pivot을 바꾸지만 뒤 live selection/placement/angle 변경은 대상을 바꾸지 않는다. 다른 문서·missing target/필수 placement·caption/empty scope는 전체 lapse다.
- caption 및 group descendant는 UI block, rectangle arbitrary angle은 UI에서 부분필터/보정하지 않고 backend가 transform_rectangle_unsupported로 전체 원자 거절한다. exact quarter-turn·좌표 bounds·no-op/Undo/replay는 기존 API다. graph/stored stereo/marks·graphic shape/width·hierarchy/refs/styles는 geometry 외 보존하나 drawing/stereo disagreement는 가능하다.
- 기존 공통 mutation/restart 정책이며 graphics create/endpoint/width의 특별 no-replay가 아니다. transform_plan preview 호출·custom pivot·rotation canvas gesture·새 API/catalog/native26/provider 변경은 없다. P36은 `in_progress`; tests/review/CI는 pending이며 진행 중 browser를 pass로 쓰지 않는다. [P36f 기록](verification/p36f-selection-rotation.md). 이 문서 작업은 source/test 대조만 한다.

## P36e styled graphics clipboard v3 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #210(`d1f257c`)로 병합됐고 main CI run 42335557133 success이다(위 P36 현재 기준 표).

- 기존 graphics Copy/Cut/Paste는 nullable width를 보존한다. included forest 전부 상속이면 기존 width field 없는 v2, explicit override1개라도 있으면 모든 graphic에 required nullable line_width_pt를 넣은 v3를 쓴다. 문서값과 같은 숫자도 explicit이며 outside width는 version 선택에 영향 없다.
- v2는 null까지 field 금지, v3는 각 graphic 필수·null 또는 finite0.1–10 pt이며 group에는 width field가 없다. all-null v3 입력은 허용하지만 다시 Copy하면 v2다. v2-only reader의 v3 호환은 주장하지 않으며 silent downgrade/reset은 없다. strict unknown/duplicate/header/tree/ref/setting·64KiB·500-command 한도는 유지한다.
- P36d 당시 styled subtree refusal/reset-before-copy는 historical 정책이며 현행 후보는 v3 보존이다. UI는 width별 inherited/override를 표시하고 Copy/Cut preservation을 안내한다. Use document width는 선택적 상속 reset으로 남으며 외형이 바뀔 수 있다. Cut의 exact source/process/incoming-ref와 write-before-delete·uncertainty/Undo 원자성, Paste fresh IDs/group/ref/offset·selection·exact settings match는 유지한다.
- graph v1·native v26/migration·문서 settings·chemical graph/placement/stereo·external loss는 불변이다. P36은 `in_progress`; web c9cdf4cf와 변경 중 Rust/tests source를 대조했으나 Rust/browser/full/review/CI 실행 성공을 이 문서에서 주장하지 않는다. [P36e 기록](verification/p36e-styled-graphics-clipboard.md). 아래 P36d의 refusal 문구는 그 구현 당시 경계다.

## P36d per-graphic line width 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #208(`53e7437`)로 병합됐고 main CI run 42333431290 success이다(위 P36 현재 기준 표).

- `set_graphic_line_width`는 existing line/arrow/rectangle의 필수 nullable `line_width_pt`만 바꾼다. finite0.1–10 pt 또는 null=document width 동적 상속이다. 명시 숫자가 현재 document 값과 같아도 override이며 이후 document 변경을 따르지 않는다. null reset은 effective 값이 같아도 metadata 편집이다. 새 graphics는 상속하며 add_graphic은 width 입력을 받지 않는다.
- width form은 단일 explicit graphic의 inherited/override/effective 값을 보이고 blank/Use document width로 reset한다. decimal/scientific·range·no-op·busy/IME gate와 document/revision/exact-target 큐 검증·restart no-replay를 적용한다. 실제 stroke/arrowhead outline·selection underlay·hit stroke가 effective width를 쓴다. point-based fit/arrange와 arrowhead geometry 정책은 바꾸지 않는다.
- graph/geometry/ID/shape/scene root·group/order·refs/selection·문서 및 caption/label style은 보존하며 points/move/transform도 override를 유지한다. whole transaction atomicity·Undo/Redo·revision/replay를 공유한다. width range는 line_width_out_of_range, 없는/다른-kind object는 기존 typed reason으로 거절한다.
- native v26 document/draft current·before/after history graphic에 nullable field 필수다. v1–25는 null/history-only까지 금지하고 모든 boundary를 inherited로 migration한다. 읽기는 쓰지 않고 첫 overwrite/recovery 전에 exact old bytes를 보관한다. future27은 untouched 거절하며 existing256-byte graphic reservation·64MiB physical cap을 유지한다. provider capacity fixture는 source로 확인했고 이 문서에서 실행하지 않았다.
- native clipboard v2는 그대로이며 explicit width가 selected subtree 어디에 있든 전체 Copy/Cut을 clipboard_scene_graphic_line_width_unsupported로 거절한다. 문서값과 같은 explicit width도 해당한다. UI는 각 graphic을 Use document width로 명시 reset하면 외형이 document width를 따를 수 있다고 안내한다. silent stripping/부분 copy·cut은 없고 outside override는 보존한다. chemical export는 기존 scene_object loss이며 styled roundtrip을 주장하지 않는다.
- Rust production e6e3b45에 대해 targeted Rust27건 통과는 부모 보고 근거다. 이 문서 작업은 source/test 대조만 했고 웹/full/양 리뷰/CI는 pending이다. P36은 `in_progress`; 선행 #207은 merge afe6410이며 post-merge main run42329036170은 당시 별도 pending이었고 이후 browser job failure로 확인됐다(#209 후속). [P36d 기록](verification/p36d-graphic-line-width.md).

## P36c explicit Graphic tool 생성 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #207(`afe6410`)로 병합됐고 main CI run 42329036170 failure, 이후 #209이다(위 P36 현재 기준 표).

- Graphic(G)에서 Line/Arrow/Rectangle을 명시 선택한다. 초기 shape는 null이며 선택 전 canvas press는 생성하지 않는다. 기존 atom/bond/graphic 위에서도 graph edit 없이 두 점 gesture를 시작하고 existing Scene Add controls는 유지한다.
- press document/revision/shape/service generation/start point를 capture한다. inverse SVG screen 좌표로 pan/zoom을 반영하고0.01 pt rounding·finite inclusive±100000 pt와3 client px threshold를 유지한다. move는 실제 renderer의 local preview만 바꾸며 쓰지 않고 valid release는 ordered press/release points의 add_graphic1개만 제출한다. parent/index를 생략해 선택 group과 무관한 fresh page root다. 반응/전자 의미·snapping/clamping/aspect lock은 없다.
- Escape/pointercancel/lost capture/blur/Fit/Reset·문서/revision/tool/shape/관찰된 service generation 변경은 preview를 버린다. Space/middle pan이 press에서 우선한다. 제출한 shape/points는 복사·고정하고 큐에서 document/revision/service를 재검증한다. 미관찰 restart는 expired request 거절을 낼 수 있지만 replacement process에 생성 edit를 자동 replay하지 않는다.
- existing objects/group/order/refs·graph/placements/stereo/settings는 새 page root 외에 보존한다. 기존 add_graphic atomic/fresh IDs/selection history/Undo/Redo와 native v25를 재사용하며 command/schema/provider 변경은 없다. 새 shapes·curves/reaction/electron arrows·images·clip/layers/styles/layout·group insertion gesture는 추가하지 않는다.
- P36은 `in_progress`; 선행 P36b #206은 final f36550d에서 merge76016170fe68fb5ad188d04ed26153cdcdc911ba로 병합됐고 PR CI42324595907 check/browser가 성공했다. 그 post-merge main run42325796411(당시 pending, 이후 success)과 P36c full checks·양 리뷰·CI pending을 구분한다. 기존 browser regression 검사 진행을 성공으로 기록하지 않는다. source/test 대조만 했으며 제품 검사 실행 주장은 없다. [P36c 기록](verification/p36c-graphic-creation.md).

## P36b 단일 graphic canvas endpoint drag 후보

- 당시 기록 표지: 이 항목의 pending/대기/open 문구는 작성 당시 상태다. 현재는 #206(`7601617`)로 병합됐고 main CI run 42325796411 success이다(위 P36 현재 기준 표).

- Select에서 정확히 한 explicit noncoincident line/arrow/rectangle에만 두 endpoint handles를 보인다. group 자체·복수/mixed selection에는 없고 직접 선택한 grouped child는 가능하다. coincident stored points는 허용하되 numeric endpoint form으로 편집한다.
- press-time document/revision/정확한 graphic/point/pointer를 capture하고 실제 SVG inverse screen transform으로 prior pan/zoom을 반영한다. handle 안 press offset을 보존한 pointer delta로 선택 point만 바꾸며 반대 point는 그대로다. 기존 canvas rounding·finite±100000 pt와3px drag threshold를 유지하고 snapping/clamping은 없다. Space/middle pan이 press에서 우선한다.
- move는 실제 graphic renderer의 local preview만 바꾸고 transaction을 보내지 않는다. valid release는 기존 update_graphic_points1개로 commit하며 no-op/Undo/Redo·ID/shape/group/refs/graph 보존과 native v25를 재사용한다. schema/command 추가는 없다.
- Escape/pointercancel/lost capture/blur/Fit/Reset은 preview를 버린다. document/revision/selection/tool/target geometry/kind/group 변화는 gesture를 무효화하며 큐에서 다시 검증한다. restart 후 미확정 edit 자동 재전송은 없다. bounding-box resize·multi/group/rotation handles·새 도형/image/clip/layers/style/과학 화살표 의미는 미지원이다.
- HEAD79434f2 source 대조만 했다. P36은 `in_progress`; 선행 P36a PR#204 merge pending(당시; 이후 병합·main CI success)과 P36b full checks·Codex/독립 fresh review·PR CI pending을 구분한다. 부모/web 담당의 진행 중 general smoke를 성공으로 쓰지 않는다. [P36b 기록](verification/p36b-graphic-endpoint-drag.md).

## P36a 기존 graphic 두 점 좌표 편집 (#204 merged, main CI 성공; 아래는 당시 기록)

- `update_graphic_points`는 concrete graphic object ID와 정확히 두 points를 받아 기존 line/arrow/rectangle의 좌표만 교체한다. 각 x/y는 finite·inclusive±100000 pt이며 reversed/coincident도 허용한다. arrow의 두 번째 점은 tip, rectangle은 저장 순서를 보존한 두 opposite corners다. shape/ID·group/parent·roots/order·incoming/outgoing references·다른 객체·graph/placement/stereo/settings를 유지한다. 반응/전자 의미는 추론하지 않는다.
- 필드/두 점 개수/type/null·shape 등 unknown field는 invalid_request, 범위 초과·없는 객체·다른 kind는 invalid_command다. 전체 transaction 원자성·동일점 no-op·Undo/Redo·selection·revision·same-process replay를 공유하며 새 native schema/version 없이 v25 object/history/draft/save 경로를 쓴다.
- 실제 Graphic endpoints panel은 선택한 scene graphic1개의 x1/y1/x2/y2를 pt로 편집한다. decimal/scientific 입력·invalid/busy/no-op/IME gate와 captured document/revision/target 검증을 적용한다. 큐에서 revision·geometry·group/target이 바뀌면 lapse하며 restart 후 미확정 편집은 자동 재전송하지 않는다.
- resize/endpoint drag handles·새 도형·curve/reaction/electron arrows·scientific glyph·image·clip/layer/style/layout은 추가하지 않는다. P36은 `in_progress`; Rust0650f7a·web66eac34 소스를 대조했으며 테스트·빌드·browser·두 리뷰·PR CI는 대기다. [P36a 기록](verification/p36a-graphic-points.md). 이 문서 작업은 실행 검증이나 전체 P36 완료를 주장하지 않는다.
- 배송 후속: P36a PR #204는 main26962b6으로 병합되었다. post-merge main CI는 부모 인계 당시 pending이었고 이후 run 42323974348 success로 확인됐다. 위 구현-session 검사/리뷰 대기 문구와 구분한다. P36 전체는 계속 `in_progress`다.

## P35 bounded 완료 (main #203, PR/main CI success)

P35a–n/Et #185 및 #201/#202에 더해 #203 fragment script runs가 main84ef063으로 병합되었다. #203 final head bdc331f의 PR CI42320918256과 post-merge main CI42322504482는 check/browser 모두 성공을 직접 확인했다. 기존 #201/#202의 PR CI와 리뷰/fix 근거도 감사에 보존했다.

승인된 실제 graph 보존·display-only 정책 아래 unchanged P35 scope/acceptance의 caption multi-style/script/alignment, typed atom 편집의 의미 구분, retained Et/fragment text/script 편집, Unicode/long-text/run/codec index 검사 및 native history/save/reopen 근거가 충족되어 bounded P35를 `done`으로 기록한다. fixed-Et-only 공백은 해소되었으나 arbitrary atom rich runs·nickname atom union/dictionary/parser·external caption/display roundtrip·일반 legacy rendering 동등성을 구현한 것은 아니다. 상위 RENDER-01/STYLE-01은 partial 경계를 유지한다.

이 문서 branch는 #204 main26962b6 위로 rebase하며 P36a 문서/요구사항을 보존했다. #204의 post-merge main CI는 당시 부모 인계에서 pending이었고 이후 run 42323974348 success로 확인됐다(위 P36 현재 기준 표). P36은 `in_progress`다. 이 완료 문서 자체의 integration 검사·리뷰·CI는 별도이며 문서 작업에서 tests/build/browser를 재실행하지 않았다. [완료 근거와 제한](verification/p35-completion-audit.md)을 현재 기준으로 사용한다. 아래 후보·대기 문구는 각 구현 당시 기록이며 확정 배송/검증 상태는 감사가 우선한다.

이 문서는 완료된 작업과 다음 개발 경계를 전달한다. 인계 문서를 읽는 것만으로 다음 기능 구현을 시작하지 않으며, 새 세션에서 사용자가 요청한 범위를 따른다.

## P35q retained fragment display script runs 후보

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- 기존 display에 `set_fragment_display_runs`로 전체 `[{text,script}]`를 명시 교체한다. script는 baseline/subscript/superscript만 허용한다. 각 run nonempty·전체 nonblank single line·합계128 UTF-8 bytes이며 별도32-run 제한은 없다(최대128 nonempty runs). control/line separator·빈 run/list·초과 text·잘못된 wire 타입을 거절한다. 입력 run 경계/문자열은 merge/normalize하지 않는다.
- `contract_fragment`/`set_fragment_display_text`는 정확히 하나의 baseline run으로 설정한다. 같은 concatenated text라도 기존 script/run 경계가 있으면 baseline reset 편집이며 Undo로 복원한다. snapshot은 text=run 정확한 연결과 runs를 모두 제공한다. 이전 snapshot의 runs 생략은 baseline으로 읽되 mismatch/invalid runs는 거절한다.
- 모든 run은 document label style을 상속하며 small-size/vertical shift와 실제 SVG shared trim/fit/hit/selection bounds를 적용한다. 실제 UI는 run add/remove·script·Apply와 IME gate·plain text baseline reset 경고를 제공한다. run 사이 shaping은 보장하지 않아 결합 문자/emoji sequence를 한 run에 두도록 안내한다. text/script는 화학 추론 없이 retained graph와 모든 과학 계산을 그대로 둔다.
- native v25 current/history는 runs 필수·top-level text 금지다. v24는 text 필수·runs 금지이며 history-only도 엄격히 검사해 모든 current/undo/redo text를 baseline1개로 migration한다. v1–23 empty map migration과 정확한 old document/draft bytes의 first overwrite/recovery archive를 유지하며 future v26은 untouched 거절한다. baseline1개는 v24 admission weight를 보존하고 추가 run별64 bytes metadata를 기존 current48MiB/history8MiB·physical64MiB 한도에 포함한다.
- P35p shape/overlap/reveal/geometry·export rendering loss·native clipboard/Cut/template 교차 거절을 유지한다. 일반 nickname dictionary·text-to-graph·external run roundtrip·per-run font/color/weight/style override는 없다. P35는 `in_progress`; 실행·두 리뷰는 대기이며 이 문서 작업은 성공 증거를 주장하지 않는다. [P35q 기록](verification/p35q-fragment-display-runs.md).

## P35p 명시 retained-graph fragment display 후보

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- `contract_fragment`는 existing member IDs·instance·anchor·plain text를 명시해 화면만 축약한다. `set_fragment_display_text`로 문자열을 바꾸고 `expand_fragment`로 원래 좌표를 드러낸다. 문자열은 nonempty 한 줄·최대128 UTF-8 bytes이며 null/reset dictionary·화학 해석은 없다. 실제 graph/ID/state/stereo/좌표와 모든 과학 계산을 보존한다.
- 단일 명시 배치, anchor를 포함한 unique1–2000 member(문서 atom 한도 내), 중성 기본 element·induced connected acyclic single tree·anchor 외부 unmarked single boundary 정확히1개만 지원한다. query/nondefault states·ring·다중 boundary/배치·Et/다른 fragment 겹침·member/외부 이웃의 local mark/stereo/group은 거절한다. 부분 geometry나 관련 chemistry 변경은 같은 Undo 단계에서 자동 펼치며 전체 rigid move/transform은 표시를 유지한다.
- UI는 explicit member/anchor/text·실제 retained IDs와 “Display text does not define chemistry”를 보여 준다. label typography·실제 SVG shared trim/fit/hit/selection bounds를 쓰고 화학 export는 full graph와 `abbreviation_display` rendering loss다. native clipboard/Cut/template export는 member 교차를 거절하고 Expand를 안내한다.
- native v24 document/draft current/history는 `fragment_displays`를 필수로 읽는다. v1–23는 empty/current/history-only 새 필드를 모두 거절하며 empty map으로 migration한다. 읽기는 쓰지 않고 첫 overwrite/recovery 전에 exact old bytes를 보관한다. future v25는 untouched 거절한다. 기존 current48MiB/history8MiB admission·physical64MiB 한도에 member/text를 포함한다.
- 이 항목은 P35o 이후 추가 후보이며 P35a–n 병합/CI 근거와 별개다. P35는 `in_progress`; 일반 nickname dictionary·text-to-graph·external label roundtrip·일반 multistyle chemical label은 미지원이다. 테스트·빌드·cargo check·browser와 Codex/독립 subagent 리뷰는 대기다. 문서 source 대조만 했으며 실행 검증을 주장하지 않는다. [P35p 기록](verification/p35p-fragment-display.md).
- 기존 Et 정책과 같이 외부 boundary 이웃 원자의 좌표만 이동하면 표시를 유지한다. 그 이웃의 atom state·boundary bond·local stereo 변경이나 retained member의 부분 이동은 자동 펼친다.

## P35o 기존 ethyl 그래프의 plain display label 후보

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- 기존 collapsed ethyl의 표시 문자열만 한 줄 nonempty Unicode·최대128 UTF-8 bytes로 편집한다. `update_abbreviation_label`의 필수 `text`는 문자열 또는 명시 `null`이며 null은 기본 `Et`로 reset한다. 공백만인 문자열·control·줄 구분자는 거절한다.
- UI는 “Text does not define chemistry”를 명시한다. 임의 텍스트를 화학식·원소·nickname·fragment로 해석하지 않으며 실제 C2 graph/ID/state/좌표/stereo·identity·formula는 그대로다. 문서 label typography와 실제 SVG shared trim/fit/hit/selection bounds를 적용한다.
- native v23 document/draft는 별도 `display_labels` current/history를 엄격히 읽고 v1–22는 기본 Et로 migration한다. old header 뒤 current/history-only 새 필드는 거절하며 첫 overwrite/recovery 전에 기존 exact bytes archive를 유지한다. v24는 untouched 거절한다. 화학 export는 full graph와 기존 `abbreviation_display` rendering loss, native clipboard/Cut/template 제한은 유지한다.
- 일반 multistyle atom/약어 label·새 fragment 정의/편집·parser·external label roundtrip은 미지원이다. P35는 `in_progress`다. 회귀는 작성 중이며 테스트·빌드·cargo check·브라우저 실행 및 Codex/독립 subagent 리뷰는 아직 대기다. 이 문서 작업은 실행 검증이나 완료 리뷰를 주장하지 않는다. [P35o 기록](verification/p35o-display-label.md).
- main P35 문서 감사 `4ab1e84`(#200)를 통합했다. P35a–n의 병합·CI 근거와 원 scope 미완료 판단은 유지하며, P35o는 별도 추가 후보로서 실행·리뷰 대기다.

## 완료된 환경과 브랜치 정리 규칙

- 테스트가 끝나면 필요한 결과·실패 증거를 보존한 뒤 완료된 일회성 테스트 환경과 해당 작업 소유의 프로세스·빌드 산출물·임시 데이터·worktree를 모두 정리한다. 테스트·빌드·브라우저·서버나 다른 작업이 사용 중이면 삭제하지 않는다. 재실행·조사 대기는 진행 중인 작업이다.
- PR 병합과 정확한 topic branch/head를 확인하고(squash/rebase 포함), 이후 미병합 커밋이나 의존 작업이 없으면 완료된 일회성 worktree와 로컬·원격 topic branch를 삭제한다. main과 장기 유지 브랜치는 보존한다.
- 사용자 데이터, 기존 수정·untracked 파일, dirty하거나 사용 중인 worktree와 진행 중인 작업은 보존한다. 소유권·사용 여부·완료 여부가 불명확하면 삭제하지 않고 경로/브랜치와 보류 이유를 인계한다. 자세한 절차는 [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md#clean-up-completed-work)를 따른다.

> 아래 P34a–i "후보" 절은 작성 세션 당시의 기록이다. 모두 병합됐고 병합 커밋의 main CI가 통과했다: #174 `71321a93` run 42157171701, #175 `561be7b9` 42166674520, #177 `af6c724e` 42168367473, #178 `91938d29` 42173476812, #180 `16189889` 42179502426, #181 `f51e0ed7` 42183065797, #182 `80e32043` 42185690561, #183 `8edcfeb6` 42189517364, #185 `ba95baaa` 42224417712, #201 `00332b51` 42313107876. "실행하지 않았다"·"in_progress" 문구는 그 당시 상태다.

## P34i 기존 ethyl 그래프의 Et 표시 축약 후보

- 사용자 결정은 실제 그래프 유지·화면만 축약이다. P35a `ed52406`에서 별도 `feat/p34i-ethyl-display`를 시작했다. P35a #184 squash main `cadec8e`를 통합했다. P34 전체는 in_progress다.
- `collapse_ethyl`/`expand_ethyl` transaction command와 별도 `(instance, anchor)→terminal` 표시 map이다. 단일 명시 배치·중성 기본 C2·내부 single·anchor 외부 single 경계1개만 지원하고 인접 mark/stereo/group·겹침을 거절한다. graph/ID/state/좌표/stereo를 변경하지 않는다.
- Et label·visible projection을 draw/hit/underlay·marquee에 적용하고 클릭은 pair/internal bond 전체를 선택한다. 전체 rigid move/transform은 유지하며 관련 chemistry·부분 geometry·배치 수 변화는 같은 Undo 단계에서 자동 펼친다. 펼침은 원래 좌표 그대로다.
- P35a native v8 caption을 보존하는 v9 document/draft/history migration이며 old header 뒤 current/history-only 표시 필드도 거절한다. 기존 byte archive·replay/recovery 경로를 재사용한다. caption 현재48MiB·이력8MiB 예산에 Et 현재 표시와 before/after 이력도 포함한다. v8 복구 후 무변경 autosave는 원본을 유지하고 다음 실제 편집 초안만 v9로 쓴다.
- MOL/SDF/SMILES/CDXML/CDX는 전체 graph와 `abbreviation_display` rendering loss다. native graph copy/Cut/template export는 compact member와 교차하면 명시 거절한다. DATA/provider·약어 parser·자동 인식·다중 boundary/배치·rich-text 약어·layout은 없다.
- Domain/Application/provider/client/HTTP=CLI/실제 production browser 회귀를 작성했다. 독립 fresh-context 리뷰의 covered boundary selection P2를 전체 pair selection 합치기와 browser 회귀로 수정했다. 사용자 지시로 테스트·빌드·브라우저·push는 실행하지 않았다. rustfmt만 실행했으며 CI/실행 검증은 pending이다. [검증 기록](verification/p34i-ethyl-display.md)을 따른다.

## P35a 독립 Unicode caption 후보

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- PR #184 CI `42201768786`의 미래 버전 거절 회귀는 현재 v8을 미래 버전으로 꾸민 낡은 fixture가 원인이다. provider/header 거절은 유지하고 미래 입력만 v9·지원 목록1–8로 수정했다. HTTP/CLI smoke의 동일 거절 및 migration 저장 결과 세 곳도 v8에 맞췄다. schema를 v9로 올린 변경이 아니다. 사용자 cleanup 중 테스트·빌드·브라우저·push는 실행하지 않았고 재실행 대기다.
- Codex P1 후속: caption이 현재/이력에 있으면 current48MiB+history8MiB 보수적 persistence weight를 적용한다. 최근 transaction 자체가 한도를 넘으면 `caption_persistence_limit`로 원자 거절하고, 기존 undo부터 trim해 accepted edit의 최근 Undo를 남긴다. native64MiB 상한·escaped UTF-8/run metadata·문서/초안 wrapper 및 bulk save/reopen/Undo 회귀를 작성했으며 실행 대기다.
- 최신 main 기반 `feat/p35a-unicode-caption` 후보. P35 전체는 in_progress다. 약어·원자 표기의 의미를 새로 정하지 않으며 caption은 그래프와 독립이다.
- 새 Caption scene kind와 explicit 전체 run `baseline|subscript|superscript`·anchor 편집, 한 Undo 단계·no-op·원자성·request replay·native v8 문서/이력/초안·v1–7 migration을 연결했다. 이전 파일/초안의 첫 overwrite/recovery는 기존 byte 보존 규칙을 따른다. 이전 버전의 history-only caption도 거절한다.
- 1–32개 nonempty run·총16384 UTF-8 bytes·single line·Unicode White_Space 기준을 적용하고 원문 정규화나 화학식 해석은 없다. caption을 포함한 arrange/transform/graphic clipboard는 전체 명시 거절한다. move/group/delete/reference/Scene·canvas click은 지원한다.
- 실제 run 입력·IME gate·script 선택과 SVG natural text·loaded-font getBBox bounds를 연결했다. native text 보존과 폰트·복잡한 shaping의 시각 재현은 별개이며 run 사이 grapheme shaping은 보장하지 않는다. MOL/SDF/SMILES/CDXML/CDX drawing export는 caption 손실 동의가 필요하다.
- Domain/Application/provider/client·HTTP=CLI와 real-backend production caption UI/browser 회귀를 작성했다. 독립 fresh-context 리뷰3건(catalog 수·White_Space FEFF·script type)을 수정했다. 테스트·빌드·브라우저·mutation·push는 사용자 지시로 실행하지 않았다. `cargo fmt --all`만 수행했다. 상세: [검증 기록](verification/p35a-unicode-caption.md).

## P34h 기존 원자에 Kekulé 6탄소 고리 연결 후보

- #182 main `80e3204` 기반 별도 `feat/p34h-attach-kekule-ring` 후보다. P34 전체는 in_progress이며 약어 표시 모델은 사용자 결정 대기다.
- `attach_ring`도 optional `pattern:single|kekule`을 받는다. 생략/single·size5/6는 기존 graph/geometry/notes를 유지하고 kekule은 size6만 가능하다. 내부 edge0/2/4 double·1/3/5 single, 외부 connector는 single이다. null/unknown/non-string은 invalid_request, size5+kekule은 ring_pattern_invalid다.
- 기존 single connector의 target stereo clearing·group prune/notes·atomic rollback·history/replay/save를 재사용한다. 새 과학 추론·H/valence 보정·약어·schema·provider·fusion/spiro는 없다.
- 실제 Attach size6에 패턴 선택을 보이고 기존 Attach 진입 single reset을 유지한다. canvas gesture press의 pattern/size가 prop rerender나 queue/recovery 중에도 바뀌지 않는다. client는 phase·single connector와 notes를 검사한다.
- Domain/Application·client·HTTP=CLI·production UI/gesture/frozen recovery browser 회귀와 문서를 작성했다. 부모 지시로 테스트·빌드·브라우저·push는 실행하지 않았다. [P34h 기록](verification/p34h-attached-kekule-ring.md)의 리뷰·미실행 검증을 따른다.

## P34g 독립 Kekulé 6탄소 고리 후보

- P34f HEAD `3b3b2a7` 기반 `feat/p34g-kekule-ring` 후보다. 구현 `12bda93` 뒤 동일 tree의 #181 main squash `f51e0ed`를 통합했다. P34 전체는 in_progress다.
- `insert_ring`의 optional `pattern`은 single 기본 또는 명시 kekule이다. kekule은 독립 size6만 지원하며 0→1/2→3/4→5 double, 나머지는 single이다. size5 조합은 ring_pattern_invalid이고 null/unknown/non-string은 invalid_request다. Attach는 pattern을 받지 않고 기존 single을 유지한다.
- geometry·현재 bond length·fresh IDs·한 Undo 단계·atomic rollback·replay/save/reopen과 immutable ring recovery를 재사용한다. client는 패턴별 정확한 bond order를 확인한다. UI는 독립6에서만 패턴을 보이고5/Attach 전환시 single로 되돌리며 busy/drag 중 잠근다. 클릭 시 패턴은 큐에 고정된다.
- Domain/Application·HTTP=CLI/client·실제 production UI recovery browser 회귀를 작성했다. 부모 지시로 테스트·빌드·브라우저·push는 실행하지 않았다. [P34g 기록](verification/p34g-kekule-ring.md)의 리뷰·미실행 검증을 따른다.
- 약어는 사용자 의미 결정 대기이며 collapsed entity·저장 schema·DATA/provider·fusion/spiro·입체 유도·방향족 판정/layout은 추가하지 않는다.
- 부모 실행의 `7ce6021` targeted에서 Domain12개는 통과했으나 Application4/5에서 size5+kekule의 reason이 누락됐다. Domain의 ring reason을 ApplicationError로 전달하지 않은 제품 mapping 누락을 typed RingRefusal로 수정하고 기존 단정·v1/operation reason/index 비교·direction 동종 경계를 보강했다. 수정본 테스트·빌드·브라우저는 미실행이다.

## P34f 말단 atom template replacement 후보

- P34e `7ce1c66` 기반 별도 `feat/p34f-template-replace` 후보이며 구현 `821e669` 뒤 P34e #180 main squash `1618988`을 통합했다. P34 전체 in_progress다.
- 기존 native planner의 source→AtomRef binding을 공유해 source anchor를 기존 target ID에 묶고 완전 state를 교체한다. 나머지 N−1 atom/M internal bond만 fresh IDs다. target은 한 single 외부결합만 허용하며 query/다중/고립 boundary는 거절한다. target 좌표와 외부결합 ID/끝점/mark·참조·이웃 stereo/group을 보존한다.
- `document.template_replace_plan`/`document.template_replace`는 explicit file/instance/source-anchor/target/revision/selection을 받는다. preview는 clone일 뿐이고 apply는 atomic mutation/replay다. 단일 성분·동일 style·단일 배치·source-anchor stored stereo 거절·500-command 한도를 유지한다. source 다른 입체는 기존 canonical remapping이다. identical one-atom 교체는 no-op이며 저장 schema 변경·삭제/새 connector·valence gate/H 보정은 없다.
- 현재 공개 catalog는40개·기본 실행30개다. 새 replacement는 operation 두 개이며 transaction sub-operation48개(37 commands/11 capabilities)는 그대로다. `d1e71b1` full의 stereo_group_wire 낡은38개 기대값 실패 뒤 전체 catalog 고정값/목록을 대조해 수정했으며 수정본 full/CI는 pending이다.
- 실제 웹 Replace terminal atom…에서 파일 검증→빈 explicit choices→preview의 target before/after state·retained boundary 확인→apply를 연결했다. input/snapshot/process offer 무효화와 immutable recovery를 재사용한다. 약어·fusion/spiro·다중 boundary·layout은 후속이다.
- Domain/Application·공통 client·HTTP=CLI 및 실제 file/backend browser 회귀를 작성했다. 부모 지시로 테스트·빌드·브라우저·mutation·push는 실행하지 않았다. [P34f 기록](verification/p34f-template-replacement.md)의 리뷰·검증 대기를 따른다.

## P34e 명시 사용자 template anchor 연결 후보

- P34d HEAD `8113f0f` 기반 `feat/p34e-template-attach` 후보다. 선행 변경 병합·최신 main 통합과 실행 검증은 후속이며 P34는 in_progress다.
- native v1 파일 본문을 바꾸지 않고 `document.template_inspect`·`document.template_plan`·`document.template_attach`를 추가했다. 단일 연결성분·명시 source anchor/target/instance·finite nonzero direction·동일 style·단일 배치만 지원한다. geometry는 target+현재 bond length 방향까지 평행이동하며 N fresh atom/M internal bond/connector single 하나다. source-anchor center/incident double 저장 입체 손실은 거절한다.
- 다른 source states/marks/stereo remapping은 기존 paste 계획이다. destination의 clearing/group prune/notes는 마지막 일반 AddBond 그대로다. selection은 fresh atoms/internal bonds만이며 connector/target은 자동 선택하지 않는다. clone preview는 ID/history/selection을 예약·수정하지 않고 실제 apply는 revision/mutation gate에서 다시 검증한다. replay/Undo/Redo/save 경로를 재사용한다.
- 실제 파일 dialog는 검증→빈 source/target 선택 및 명시 dx/dy 입력→preview→attach다. 입력/file·document/style/revision/process 변화는 offer를 무효화하고, 후보 snapshot은 live 채택을 금지한다. 동일 request/body/process recovery와 닫힌 dialog 뒤 확인 UI를 유지한다. OS clipboard에는 접근하지 않는다.
- Domain/Application·HTTP=CLI/client·real-backend template browser 회귀를 작성했다. 독립 fresh-context 리뷰의 copied-stereo ID-only P2는 완전한 canonical remapping/statement 비교와 변조 회귀로 수정했다. 부모 지시로 테스트·빌드·브라우저·mutation·push는 실행하지 않았다. [P34e 기록](verification/p34e-template-attachment.md)을 따른다.
- fusion/spiro/replace·복수 anchor/polymer attachment·약어·라이브러리·layout/collision/conformation·외부 DATA/원본 geometry/DLL은 범위 밖이다. 모델·저장 schema 변경은 없다.

## P34d 사용자 그래프 템플릿 파일 후보

- P34c `36893cc` 기반 `feat/p34d-user-template` 후보이며 #177 main과 #179 smoke 종료 경합 fix(`02def38`)를 통합했다. P34는 in_progress다.
- 실제 웹 User graph templates에서 전체 연결 성분 선택을 기존 native copy로 준비하고 명시 Download template으로 이름 있는 파일을 저장한다. 본문은 `chemifree.clipboard` v1 그대로이며 crossing bond·scene 혼합·enhanced stereo·자체완결되지 않은 입체는 거절한다. 파일 이름은 메타데이터 스키마가 아니다.
- 명시 File 선택은 64KiB·엄격 UTF-8로 읽기만 하며 기존 decoder 검증은 Insert template 때 수행한다. 재선택·닫기·문서/process 변경의 지연 읽기를 버리고 다운로드 offer는 원본 snapshot 변경 시 숨긴다. 단일 destination placement·정확한 style·명시 pt translation과 fresh IDs/선택/한 Undo 단계·저장/복구는 기존 native paste다. 큐에서 process를 재확인하며 lost reply는 동일 body/request/process만 확인한다.
- 새 DATA/provider activation·legacy geometry·템플릿 라이브러리·자동 attachment/교체/회전/layout·약어는 없다. 사용자 파일 I/O는 browser adapter이고 기존 source states/attachment_points를 소비하지 않는다.
- 실제 다운로드→파일 재선택→real backend 삽입·거절·Undo/Redo·save/reopen·지연 읽기·실제 service restart·lost reply 회귀를 `npm run test:browser:user-template`와 CI에 작성했다. 부모 지시로 테스트·빌드·브라우저·mutation·push는 실행하지 않았다. [P34d 기록](verification/p34d-user-template.md)에 범위·검증 대기·리뷰를 기록한다.
- 부모의 `5c9e148` 격리 targeted lint/type/client/build·전용 template browser는 통과했다(`/tmp/chemifree-p29d-verify-j4KjPa/p34d-browser4.log`). #179를 합친 현재 통합본의 full/CI는 별도 pending이다.
- 통합 `a19062d` full은 traceability에서 전용 browser evidence의 공통 check 비호출과 집계 불일치로 실패했다. 검사를 약화하지 않고 새 `OPS-01.user-template-files` 부분을 적격 공통 evidence가 없는 `unverified`로 고치고 양쪽 집계를108개로 맞췄다. targeted 통과는 유지하며 수정본 full/CI 재검증은 pending이다.

## Browser smoke 종료 시 요청 기록 경합 보강 후보

- main `af6c724` 기반 `fix/browser-smoke-teardown`은 완료된 smoke 뒤 async requestfinished logger가 browser.close와 경합하는 문제를 수정한다. response event에서 status를 동기 보관하고 완료/실패를 동기 기록하며 cleanup 전에 이 observer의 listener만 제거한다. 기존 browser 오류 감지·검사 단정은 유지한다.
- node event-boundary 회귀 5개를 `npm run test:checks`에 연결했다. 부모 지시로 테스트·빌드·브라우저·push는 실행하지 않았으며 full/CI는 pending이다. 원인·독립 리뷰·미실행 검증은 [기록](verification/browser-smoke-teardown.md)을 따른다.

## P34c 기존 원자에 고리 치환기 연결 후보

- P34b `86c584c` 기반 `feat/p34c-attach-ring` 후보다. 선행 PR 병합 후 최신 main을 합쳐 검증하며 P34는 in_progress다.
- shared `attach_ring`은 명시 atom/instance, finite nonzero direction, optional size5/6(생략6)을 받아 N개 기본 C·N+1 single을 fresh IDs로 추가한다. 하나의 exocyclic single로 붙이며 원자/기존 결합 공유·교체는 없다. 현재 bond length와 최신 target 위치를 쓰고 전체 transaction rollback/history/replay/save 경로를 재사용한다.
- 마지막 연결은 기존 insert_bond다. target center·target 끝점의 double configuration 폐기, group prune와 notes는 기존 의미 그대로이며 marks/무관한 stereo/기존 atom state/scene/selection을 보존한다. 새 valence gate·H 보정·attachment-point 소비·입체 유도는 없다.
- 실제 웹 R에 Independent/Attach to atom 명시 mode, atom drag·captured size/vector·unmarked unsnapped preview와 immutable ring recovery를 연결했다. click/empty drag는 추측하지 않는다. client는 정확한 stereo/group 변경과 notes feature/path/disposition 집합까지 검사한다.
- Domain/Application의 일반 add_atom/add_bond oracle·HTTP=CLI·client·production workspace browser 회귀와 CI 연결을 작성했다. 부모 지시로 테스트·빌드·브라우저·mutation·push는 실행하지 않았다. [P34c 기록](verification/p34c-attached-ring.md)에 범위·남은 검증·리뷰를 기록한다.
- fusion/spiro/replace·방향족·다른 크기·사용자 template·약어·복수 배치·layout/collision/conformation·외부 DATA/template geometry/DLL은 범위 밖이다.

## P34b 독립 탄소 5원 고리 후보

- P34a HEAD `5a8c20e`에서 분리한 `feat/p34b-five-ring` 후보다. P34a squash `71321a9`와 restart 수정 #176의 main `5be98a8`을 합쳤으며 P34b 자체는 아직 병합·납품 완료가 아니다. 이전 통합본 `6d84d85`의 전체 격리 검증은 통과했으나 #175 CI browser가 restart/Reload 경주로 실패했다. 최신 통합본의 전체 격리 검증과 PR CI는 pending이다.
- `insert_ring`에 optional `size:5|6`을 더했다. 생략은 기존6, explicit null·다른 숫자·비정수·문자열은 invalid_request다. Domain의 닫힌 RingSize와 독립 golden-ratio 정오각형은 현재 bond length의 5C·5 single·fresh IDs를 만든다. 기존6 좌표 산술은 유지한다.
- 실제 웹 R 도구에 5/6 선택(초기6·비저장)을 연결하고 클릭한 size를 큐/immutable attempt에 고정한다. busy 동안 size 변경을 막으며 같은 body/process로만 결과를 확인한다. 저장·Undo/Redo·selection/기존 상태 보존은 기존 경로다.
- Domain/Application·client·HTTP=CLI와 실제 production size control/frozen recovery browser 회귀를 작성했다. 실행 담당자가 `86c584c`의 targeted와 `6d84d85`의 `npm run check`·standard browser·clipboard 8개·ring browser 전체 격리 검증을 통과시켰다. 작성·통합 담당자는 별도 테스트·빌드·브라우저·mutation을 실행하지 않았다. CI·리뷰 상태와 검증 범위는 [P34b 검증 기록](verification/p34b-five-ring.md)을 따른다.
- attachment·fusion·replace·방향족·다른 크기·치환기·사용자 template·약어·복수 배치·collision avoidance·conformation은 후속이다. P34는 in_progress다.

## Autosave 재시작·명시 재조회 보강 후보

- 현재 상태: [PR #176](https://github.com/EunhakChoi/chemifree/pull/176)이 `5be98a8`로 main에 병합됐다. 최종 head `7e35063`의 [CI 42164290471](https://github.com/EunhakChoi/chemifree/actions/runs/42164290471) check/browser는 모두 SUCCESS다. 아래 bullet은 각 후보 작성 시점의 원인·미실행/실패 기록이며 현재 최종 CI 상태와 구분한다. P34b와 합친 새 snapshot의 full/CI 검증은 별도 pending이다.
- 별도 `fix/autosave-restart-reconcile` 후보는 main `71321a9`에서 분리했다. background refresh 성공/실패가 editor 오류를 지우지 않으며, 화면 snapshot의 서비스 세대가 달라지면 autosave timer·수동 retry·늦은 draft 응답·대기 중 refresh가 새 process를 무단 채택하지 않는다. 명시 Reload/reconcile과 기존 same-content edit recovery의 snapshot 채택 뒤에만 재개한다. PR #176 Codex P1을 반영해 undrafted 이전 세대의 flush는 실패 사유를 반환하며 Open/Create는 HTTP 전송 전에 원본을 화면에 남기고 Reload를 안내한다. clean/already-drafted navigation과 정상 process draft 실패의 기존 `draft_not_written` 경로는 유지한다.
- 실제 editor/autosave hook·client를 사용하는 `npm run test:browser:autosave-restart`를 작성해 CI에 연결했다. HTTP·브라우저 시간만 제어하며 실제 backend crash 검증은 아니다. 기존 smoke에는 aromaticity block의 누락된 step 이름만 보강했다. 부모 지시로 테스트·빌드·브라우저를 실행하지 않았고 current full/CI는 pending이다. 원인·리뷰·검증 대기는 [기록](verification/autosave-restart-reconcile.md)을 따른다.
- 추가 PR #176 Codex P1은 일반 edit 등의 늦은 old-process 응답을 setCurrent가 최신 세대로 다시 표시하는 경계였다. 실제 HTTP attempt의 세대를 normalization 뒤에도 메모리에서 추적하고 중앙 snapshot 채택 guard를 적용했다. safe internal retry는 새 attempt의 세대를 사용하며 Close는 별도 요청 세대 guard로 화면 제거를 제한한다. held response의 edit/Open/Create/copy/recover/reload/import/Close 회귀를 작성했고 이번 수정도 테스트·빌드·브라우저는 미실행이다.
- `635c6f9` full 격리 검사는 `npm run check` 뒤 Graph identity의 inspection이 먼저 restart를 알린 후 charge 편집하는 browser 단계에서 실패했다. 과도한 mutate 진입 거절이 기존 same-content 복구를 막은 원인이다. 새 명시 edit은 read-only 재조회·완전 content 확인 후 기존 재구성 경로로 진행하고 다른 내용은 유지·거절하도록 수정했다. read-only 알림 뒤 charge 1회·새 세대 autosave 재개와 다른-content 무변경 회귀를 추가했다. 이번 수정은 미실행이며 전체 성공으로 기록하지 않는다.
- `d944960` 전용 autosave browser는 통과했으나 standard browser는 aromaticity의 두 번째 restart 뒤 Reload→Inspect rings에서 실패했다. 명시 get이 cached token을 재사용해 다른 process의 snapshot에 origin을 잘못 붙인 원인이었다. get은 실제 session을 읽기 전/후 확인해 token·세대를 갱신하며 read 도중 교체는 거절한다. 실제 hook+AromaticityPanel의 연속 두 restart·Reload·첫 검사 성공과 client의 미통지/도중 교체 회귀를 추가했다. 현재 수정은 미실행이며 full/CI pending이다.
- `9774d4c` lint/type/client/build·전용 browser는 통과했고 standard browser의 aromaticity도 지났으나, substructure의 restart 뒤 명시 Close가 진입 guard에 막혀 실패했다. 알려진 이전 process의 clean Close/명시 discard Close는 현재 page만 비우고 replacement session/draft에는 HTTP를 보내지 않도록 보강했다. undiscarded unsaved·captured content 변경·미확정 ring/clipboard는 계속 보호하며 이미 전송한 old Close 응답의 guard도 유지한다. 이 추가 수정의 실행·full/CI는 pending이다.

## P34a 독립 탄소 6원 고리 후보

- shared Domain/Application `insert_ring` transaction command가 현재 bond length의 독립 정육각형 6C·6 single을 fresh ID로 삽입한다. 단일 명시 배치만 받고 외부 DATA·원본 template geometry·DLL을 쓰지 않는다. 기존 선택·입체·장면·settings를 보존하고 기존 저장/Undo/Redo/replay를 재사용하며 늦은 좌표/원자/ID 한도 실패도 transaction 전체를 rollback한다.
- 웹 Ring(R)은 inverse SVG 좌표의 중심 클릭을 고정한다. 다른 문서/process·배치 소실·복수 배치는 전체 거절하며 큐의 현재 bond length를 사용한다. shared immutable attempt gate의 ring kind로 미확정 변경을 잠그고 같은 ID/body/process만 확인한다. restart·terminal conflict는 명시 reload/reconcile이며 새 process 재삽입이나 OS clipboard 접근이 없다.
- domain/application·client·HTTP=CLI 회귀와 canvas/hook/client browser script 및 CI 연결을 작성했다. 부모의 공유 격리 실행 지시에 따라 이 작업에서는 테스트·빌드·브라우저를 실행하지 않았고 통과/납품 완료 근거로 주장하지 않는다. 검증과 review 상태는 [계획/기록](verification/p34a-independent-ring.md)을 따른다.
- P34는 in_progress다. attachment·fusion·replace·방향족·다른 크기/치환기·사용자 template·약어 축약/펼침·복수 배치·collision avoidance·conformation은 미구현이다.

## P33 bounded 완료 기록

- 로드맵 P33의 명시 scope/acceptance에 한해 `done`으로 기록한다. graph v1·graphic forest v2 분리, 정확히 같은 destination style, graph paste 한 placement, graph Cut 한 source placement·crossing/incoming graph reference 거절을 유지한다. graphic forest는 복수 destination placement를 허용하지만 instance·mixed graph·outgoing/graph refs·child 두 개 미만 group을 거절하고 Cut은 외부 incoming도 거절한다.
- MOL·SMILES는 기존 문서 append, CDXML text import(P33i)는 새 도면 생성이다. Instance 복제·enhanced-stereo-group graph 복사·global shortcut·custom MIME·external Cut·Windows/OLE는 범위 밖이다. OS clipboard 권한 성공·외부 앱 호환·전체 editor canvas/navigation을 clipboard harness로 입증하지 않았다. 상위 OPS/CODEC 요구사항은 partial이다.
- #172 head `7e7c921fae0ce2e4f3e6f5ff8222ca2859698dca`의 isolated `npm run check`·standard browser·8개 clipboard browser 명령과 [PR CI check/browser](https://github.com/EunhakChoi/chemifree/actions/runs/42148445439)가 통과했다. main merge `1082293`의 [post-merge CI](https://github.com/EunhakChoi/chemifree/actions/runs/42149543576)도 통과했다. 완료 문서 자체의 최종 리뷰 지적 처리와 current-head CI는 별도 확인 대상이다. 근거·제한은 [P33 완료 기록](verification/p33-clipboard-completion.md)을 따른다.
- P33k는 실제 API·Application·Domain의 graph/forest 문서 간 Copy/Paste, 원본 불변·fresh IDs/속성/내부 refs·한 단계 Undo/Redo·선택·style 거절 원자성을 확인했다. Browser clipboard transport만 대체하며 Cut의 실제 backend 연계나 전체 editor navigation을 검증한 것으로 확대하지 않는다.

아래 P33a–j는 각 slice 작성 당시의 구현·실행 기록이다. 당시 미실행/진행 중 표기는 현재 전체 검증 상태가 아니며 위 완료 기록을 따른다. 이 문서 변경에서는 test/build/browser를 실행하지 않았다.

## P33j graphic forest Cut 후보 인계

- Scene graphics clipboard의 Cut graphics가 기존 v2 graphic/group forest를 준비한다. 전체 press-time 선택과 process를 캡처하여 큐 뒤에서 검사하고 mixed graph/placement를 걸러내지 않는다. 기존 Copy 범위·순서·한도·거절에 outside-owned incoming reference 거절만 더한다. 내부 cycle/self-reference와 여러 source placement는 허용하며 Copy의 incoming 허용 범위는 그대로다.
- Cut to clipboard 클릭에서 browser write를 먼저 시작하고 성공 뒤에만 exact source snapshot/revision/process를 확인해 frozen roots의 delete_objects/subtree 하나를 보낸다. live selection 변경은 삭제·history를 retarget하지 않는다. 수동 선택/Copy는 삭제 권한이 없고 write 실패/API 부재에는 삭제 요청이 없다. 부모는 자동 제거하지 않아 empty/singleton으로 남을 수 있다.
- client는 제거 closure·부모 children·외부 references·원래 chemistry/settings/placements와 생존 좌표 비트까지 확인한다. Undo/Redo는 IDs·containment·refs·준비 당시 선택을 복구하고 clipboard를 바꾸지 않는다. write/delete는 별도 단계이며 뒤의 source 변경/거절에는 Copy만 남고 rollback/paste-back이 없다.
- scene_cut은 기존 shared 미확정 gate를 사용한다. 같은 request/body/process만 확인하고 대화상자를 닫아도 추적을 유지하며 restart/held success/terminal conflict는 명시 reload/reconcile이다. `scripts/web-scene-cut-client-check.mjs`와 실제 panel/hook/client의 `scripts/web-scene-cut-check.mjs`를 작성해 `npm run test:client`·`npm run test:browser:scene-cut` 및 CI에 연결했다. 테스트·빌드·브라우저는 이번 작업에서 실행하지 않았으며 통과 근거는 아직 없다. 새 backend operation/format/chemistry는 없고 P33은 in_progress다.

## P33h 명시적 CDXML-text 복사 후보 인계

- 기존 CDXML/CDX export panel에서 CDXML 도면 export의 loss-consent가 끝난 결과에만 Copy CDXML to clipboard·Select CDXML text·read-only text를 제공한다. transient 선택과 무관한 전체 도면 첫 배치 projection이며 손실 보고·입체/그룹 거절·digest 재동의는 기존 그대로다.
- 직접 클릭에서 준비된 문자열을 plain text로 쓰며 backend await 뒤 자동 write를 하지 않는다. 권한 거절/API 부재는 수동 선택·keyboard 복사를 남긴다. known snapshot/settings/format/process 변화는 이전 text와 버튼을 숨기고 지연된 완료가 새 panel을 채우지 않는다. 클릭에서 네트워크 재검증은 없으므로 미감지 restart를 알아내지는 못하며 시작한 OS write는 문서 전환 뒤 완료될 수 있다. Download의 기존 재-export 검증은 그대로다.
- P33h 자체는 읽기/import를 더하지 않으며 아래 P33i가 CDXML text 새 도면 생성을 연결한다. Cut·CDX base64 text·custom MIME·shortcut은 추가하지 않는다. 기존 CDXML file import는 page/molecule을 골라 새 도면을 만드는 mode:create이며 MOL/SMILES append가 아니다. 복사는 문서·selection·history를 수정하지 않는다. P33은 in_progress다.
- `scripts/web-cdxml-clipboard-check.mjs`에 실제 panel/hook/client와 HTTP·clipboard 경계만 대체한 명시 activation·동의 digest 갱신·권한/부재 fallback·keyboard 전체 선택·390px 폭·stale snapshot/process/지연 완료 검사를 작성했다. 기존 real-backend smoke에는 CDXML 수동 text/CDX 버튼 부재 회귀를 더했다. `npm run test:browser:cdxml-clipboard`를 CI에 연결했으나 이번 작업에서는 테스트·빌드·브라우저를 실행하지 않았고 성공 근거로 주장하지 않는다.

## P33i 명시 CDXML-text 새 도면 생성 후보 인계

- 74f608b 기준 독립 worktree에서 기존 CdxmlImport 폼에 Read CDXML clipboard·수동 text·Read CDXML pages and molecules를 추가했다. 읽기는 field만 채우고 별도 클릭에서만 정확한 source를 mode:read로 보낸다. UTF-8 120KiB·명시 cdxml이며 CDX/base64/HTML 형식 추측은 없다. 지연 읽기는 새 source/manual 편집·process 변경을 덮지 않는다.
- 기존 page/fragment 선택→title→projection preview/mapping/losses→명시 동의→mode:create를 재사용한다. 현재 도면 append가 아니며 graph/selection/history는 바꾸지 않고 기존 file import의 새 도면 생성·이전 도면 autosave 동작을 따른다.
- 미확정 생성은 editor-level state/ref에 input/digest/request/process를 유지하고 source/file/choice/title/새 생성 제어를 잠근다. Saved 도면 Open으로 picker가 unmount돼도 recovery notice와 lock은 남으며 복귀 시에도 같은 시도를 확인한다. 목록 refresh/Open은 명시적 reconcile 확인을 대신하지 않는다. text가 file source를 무효화하거나 생성이 끝나면 native file input도 비워 같은 파일 재선택을 허용한다. Check CDXML creation outcome은 같은 createOnce 결과만 확인한다. restart/held old-process success는 새 도면을 채택하지 않고 Saved documents를 명시 확인한 뒤 시도를 비울 수 있다. 성공한 생성 뒤 이전 도면 draft 실패를 새 생성 재시도 이유로 삼지 않는다.
- 전용 browser script는 실제 form/hook/client와 scripted HTTP/clipboard로 권한/manual fallback·stale read·UTF-8 경계·source/선택/동의·중복 생성 방지·restart 미재전송을 검사하도록 작성했고 client 회귀를 더했다. npm run test:browser:cdxml-import를 CI에 연결했으나 테스트/빌드/브라우저는 실행하지 않았다. 기존 slice 통과를 이 후보 검증으로 세지 않는다. P33은 in_progress이며 append·Cut·custom MIME·새 backend/chemistry는 추가하지 않는다.

## P32 제한된 선택·기하 납품 완료

- [#161](https://github.com/EunhakChoi/chemifree/pull/161)의 병합2c7a51847cd316b73a2324cb8a8152f95ee3ecc3과 [최종 PR CI](https://github.com/EunhakChoi/chemifree/actions/runs/42115749139)·[병합 main CI](https://github.com/EunhakChoi/chemifree/actions/runs/42117006940)의 성공을 근거로 bounded P32를 done으로 기록한다. 이 완료 문서 PR 자체의 CI는 아직 대기다.
- 최종 구현 eeb6f7a의 격리 npm run check(373 client·105/105 conformance·traceability)와 browser가 통과했다. strict routes는0/1000 stalled, no-skips browser는 skipped_steps=[]와 두 mixed selection/transform flags=true다. shared lock/private copy·MemoryMax6G·swap0, peak anon1462/cache123MiB이며 guard 제거 mutation은 회귀 실패를 확인했다.
- late one-ULP suppression·midpoint tie는 #159, 적용 후 union 중심 drift는 #161의 arrangement_center_unstable 원자적 거절로 처리했다. #161 독립 리뷰는 지적 없음이며 Codex handoff 지적은 반영됐다. [완료 기록](verification/p32-selection-completion.md)에 모든 slice의 리뷰/수정과 실패·실행 근거를 보존했다.
- 정렬/분배는 outermost whole-object, marquee는 active-placement atom 중심·graphic 두 점 포함, 명시 graph 대상은 단일 active placement다. 웹 변환은 geometry-center quarter turn/축 반사이며 rectangle은 정확한 quarter turn만 받는다. lasso/교차 선택·여러 배치 raw graph 선택·partial-atom arrangement·custom-angle/pivot 웹 UI·대각선 반사·snapping·cleanup은 범위 밖이다. 전체 OPS-01/OPS-02는 partial을 유지한다.

## P30 제한된 프로필 완료 인계

- `chem.inchi`가 Application 소유 포트와 선택적 Linux native provider로 Standard InChI/InChIKey를 생성한다. HTTP/CLI 조립은 `--inchi-library`, `--inchi-version 1.07.5`, `--inchi-sha256`를 함께 요구하고 `--inchi-timeout-seconds`(기본 5, 1–60)를 받는다. 같은 이름의 `CHEMIFREE_INCHI_*` 환경변수도 지원한다. 버전은 등록값이며 런타임 감지가 아니다. SHA는 사용자가 제시한 바이트와의 일치만 확인한다. 미설정·로딩 실패는 `inchi_unavailable`이며 다른 호스트 기능은 유지된다.
- ordinary 결합·제한된 원자가·저장된 사면체/이중결합 0D 입체만 매핑한다. AND/OR 그룹은 거절하고 도면 mark·absolute 그룹 메타데이터·native 경고는 digest 동의가 필요하다. 표준 정규화는 안내이며 canonical SMILES·동일성·입체 완전 보존을 주장하지 않는다. 원시 경고 메시지는 동의에 묶고 시간 정보가 바뀔 수 있는 native log는 진단 전용이다.
- native timeout은 협조적이며 로딩·멈춘 C 호출·mutex 대기를 끊지 못한다. unsafe는 별도 `crates/inchi-native/src/platform.rs`에 한정된다. 외부 원본 DLL을 엔진으로 쓰지 않는다. 전용 웹 패널·InChI import·다른 플랫폼은 미구현이다. 상세 계약은 CONTRACT.md의 Standard InChI 절이다.
- 현재 확인: native 경계 10/10, 공식 공개 1.07.5 실행 파일과 direct native 6개 및 Application/provider 4개(사면체 2·알켄 2) InChI/Key 정확 비교 통과. 같은 공식 배포본의 별도 실행 파일 비교이며 독립 화학 엔진 비교가 아니다. 동의 회귀 6/6, CLI 설정 통합 7/7, API/CLI 설정 모듈 각 4/4도 통과했다. 최종 head의 전체 로컬 검사와 브라우저 smoke는 통과했고 [PR #149](https://github.com/EunhakChoi/chemifree/pull/149)의 Codex 공유 고리 참조 및 독립 subagent FIFO 시작 중단 지적은 회귀 검사와 함께 수정했다. 병합 커밋은 `853bb8c391b606028d70809d0f30ca76d68e0d62`이며 [main CI](https://github.com/EunhakChoi/chemifree/actions/runs/42081222618)의 check·browser가 모두 통과해 제한된 Linux 생성 프로필의 P30은 `done`이다. 공식 비교는 명시적으로 로컬에서 실행했고 일반 CI에서는 opt-in 비교를 실행하지 않는다. 무시된 opt-in 시험은 실행 증거가 아니다.

## P32a 공유 선택 범위·이동

- document.selection_scope는 snapshot과 objects·unique {instance,atom} positions·graphics를 읽기 전용으로 반환하고 move_selection은 같은 union을 원자적으로 이동한다. subtree·atom·bond 끝점을 합치며 조상/자손·object/atom·atom/bond 중복은 한 번만 처리한다. reference·연결 성분은 따라가지 않고 graph 대상은 복수 배치에서 instance를 명시한다.
- 대상 selection과 history selection_before/after는 별개다. 미상 대상·좌표 실패는 앞선 명령까지 rollback하고 유효한 빈/0 delta는 revision/history/redo를 유지한다. 전용 conformance 두 사례와 domain/application 검사를 완료 기록에 연결했다.

## P32b whole-object 정렬·분배

- document.arrangement_plan/arrange_objects는 outermost Scene 단위의 geometry-bound align6종·equal-gap distribute2종을 제공한다. 정렬은2개 이상, 분배는3개 이상이며 endpoints 고정·leading-edge/ID 순서다. label/stroke/arrowhead는 경계에서 제외한다. 빈 기하·대상 부족·미상 객체·음수 간격·좌표 실패는 전체 거절한다.
- translation의 axis/source/target으로 coordinate+target-source를 정확히 합산해 binary64에 한 번 반올림한다. delta는 보고용 근삿값이다. 중심 정렬은 실제 반올림 midpoint 오차를 개선하는 이동만 받으며 동률의 비표현 midpoint는 유지한다. 적용 후 union 중심으로 재평가 시 추가 이동이 필요하면 arrangement_center_unstable로 preview/command 전체를 거절해 revision/selection/history/redo를 보존한다. 전용 conformance 두 사례와 수치·거절 회귀가 있다.

## P32c 공유 회전·반사

- document.transform_plan/transform_selection은 authoritative union을 명시 pivot 주위에서 변환하고 scope·before/after·drawing_stereo_may_change 안내를 반환한다. 양의 회전은 y-down page의 시계 방향이며 modulo360 항등/quarter turn은 trig 없이 정확한 endpoint 합을 한 번 반올림한다. 원자·line·arrow는 임의 각도, rectangle 자손/퇴화 도형은 정확한 quarter turn만 허용한다.
- 수평 축 반사는 y만, 수직 축 반사는 x만 뒤집는다. stored configuration·mark·enhanced group·graph·hierarchy·reference는 유지한다. drawing_stereo_may_change는 실제 입체 판정이나 loss가 아니며 일치는 chem.stereo로 검사한다. 실패는 전체 rollback, 유효한 항등/empty/no-op은 revision/history/selection/redo를 유지한다. 전용 conformance 두 사례가 있다.

## P32d Scene 웹 제어

- Scene은 align6종·distribute2종·±90° 회전·축 반사를 제공한다. group/ancestor 단위를 중복 처리하지 않으며 captured 대상과 큐의 최신 geometry를 사용한다. Group/Ungroup은 Scene 범위이고 독립 graph/live 선택을 보존한다. 정렬/분배는 whole-object 전용이며 P32f가 회전/반사를 혼합 선택에 확장한다.

## P32e canvas 복합 선택·이동

- Shift-click은 atom/bond/graphic toggle, 빈 canvas drag는 active-placement atom 중심과 두 점 모두 포함된 graphic을 marquee 선택한다. Shift는 기존 선택에 더하며 bond ID·group·whole placement는 암묵적으로 box 선택하지 않는다. label/stroke/단순 교차는 포함 기준이 아니다.
- 선택 geometry drag는 captured subtree/atom/bond union을 per-instance 한 번 preview하고 기존 move_selection 한 명령으로 보낸다. active placement 변경은 graph 선택만 지우고 Scene 선택은 유지한다. 배치 소실 시 자동 대체하지 않으며 큐에서 대상/배치 만료 시 전체 lapse한다. inverse SVG·CSS px threshold·cancel·pan/zoom은 기존 규칙을 따른다.

## P32f 혼합 선택 회전·반사

- 네 quarter-turn/축 반사 버튼은 captured Scene/atom/bond union과 graph 대상의 active placement를 잡는다. 큐의 최신 snapshot에서 전체 재검증·중복 제거 후 atom/graphic geometry 경계 중심을 explicit pivot으로 보낸다. 문서 전환·대상/배치 소실·기하 없음은 전체 lapse하고 live 선택/배치 변경으로 요청을 바꾸지 않는다. 반복 유효 누름은 최신 기하에 합성된다.
- 현재 카탈로그는 연산31(기본 실행21), transaction46(명령35·capability11), scene_tree11개다. conformance105개(accept77·reject28)는 P32a/b/c 전용6개를 포함한다. 세 웹 부분은 실제 client/browser 실행 근거로 implemented이며 전체 P32의 bounded 납품은 위 완료 기록을 따른다.

## P33a 제한된 backend native graph copy/paste 진행 인계

- `document.clipboard_copy`와 `document.clipboard_paste`를 공통 Application 경계에 연결했다. copy는 scene object 선택을 거절하고 원자 선택·선택 결합 끝점과 그 원자 사이의 induced 내부 결합을 담으며 crossing 결합 ID를 별도 보고한다. source instance는 하나뿐이어도 명시해야 하고 copy는 읽기 전용이다.
- payload는 `format: "chemifree.clipboard"`, `version: 1`의 data-only JSON 문자열이다. UTF-8 64 KiB, projected command 500개와 기존 domain 한도를 적용하며 미상 필드·중복 JSON 키·ID·끊긴 참조·부정합 상태를 거절한다. nullable isotope/query/mark도 키는 필수이며 null 값도 생략하지 않고 명시한다. 임의 명령을 실행하는 형식이 아니다.
- 기록된 원자/결합 상태·mark와 완전한 저장 0D 입체는 보존한다. 이웃이 빠진 저장 입체와 선택 원자가 속한 enhanced stereo group은 전체 거절한다. paste는 단일 destination placement와 source/destination settings의 정확한 일치를 요구하고 명시한 offset을 적용하며 fresh atom/bond ID mapping을 돌려준다. 붙인 대상을 selection_after로 둔 한 원자적 transaction으로 Undo/Redo·revision·request replay 규칙을 따른다.
- P33a 도입 시 카탈로그는 연산33개(기본 실행23개)였으며 현재 수는 P33e 절을 따른다. `p33a-final-targeted.log`에 기록된 제한 실행은 domain `native_fragment` 10/10, application `native_clipboard` 10/10, `operations` 11/11과 scoped clippy 통과다. 격리 sandbox exit 0, peak real(anon) 1,244 MiB, cap 6,144 MiB·swap 0으로 끝났다. 이 결과는 전체 check·브라우저·CI나 새 conformance 실행 근거가 아니다.
- P33은 `in_progress`다. P33a 도입 당시 backend-only였으며 P33b가 아래의 제한된 명시 browser clipboard/native-text 제어를 더한다. P33c가 단일 배치의 닫힌 graph fragment Cut을 더하며 graphic forest는 P33e/P33f/P33j, 지원 chemical-text bridge는 P33d/P33g/P33h/P33i에서 제공한다. 전체 clipboard 완료를 뜻하지 않는다. 상세 wire·거절·범위는 CONTRACT.md의 Native graph-fragment copy and paste 절을 따른다.

- clean isolated suite29 실제 실행은 107/107 passed(accept 78·reject 29, failed 0·not_run 0)이며 `native-clipboard-copy-paste-history`와 `native-clipboard-refusals-atomic` 두 사례도 통과했다. [실행 기록](verification/conformance-report.json)을 갱신했고 OPS-01.native-clipboard의 case 근거에 연결한다. 이 결과는 전체 check·브라우저·CI 완료나 P33 전체 완료를 뜻하지 않는다.

## P33b 명시적 native clipboard 웹 대화상자 후보 인계

- Copy fragment는 누른 document·selection·source placement를 잡고 기존 edit queue 뒤에서 전체를 확인한다. prepare는 읽기 전용이며 완료 후 두 번째 Copy to clipboard 클릭에서만 native JSON plain text를 쓴다. Select native text와 focus 시 전체 선택되는 read-only textarea는 keyboard/manual 복사 대안이며 browser 권한 거절·기능 부재에도 쓸 수 있다.
- Paste fragment 열기는 clipboard를 읽지 않는다. 명시 Read clipboard 클릭 또는 일반 textarea 붙여넣기를 거쳐 별도 submit 때 local service에 보낸다. pt 단위 x/y offset은 각 축에 destination bond length 한 개로 시작하며 viewport 재배치·연속 paste 자동 이동은 없다. 한 destination placement·정확한 settings 일치와 기존 원자적 거절 규칙을 유지한다.
- paste의 payload·offset·document·selection-before는 제출 때 고정하고 expected revision은 큐 실행 때 최신 값을 쓴다. lost reply는 동일 request ID/body로만 확인한다. 미확정 상태는 후속 document queue action을 잠그고 Check paste outcome을 제공하며 service restart 뒤에는 새 process로 재전송하지 않고 명시 reload로 reconcile한다.
- P33b 자체에는 background clipboard read·전역 Ctrl/Cmd+C/V/X 가로채기·payload logging/storage·Cut·scene clone·외부 clipboard format이 없으며 아래 P33c가 제한된 Cut을 더한다. 닫기/문서 전환 시 임시 dialog text를 버리며 OS clipboard는 지우지 않는다. 기존 P33a suite29 107/107은 새 웹 동작 실행 근거가 아니다. 01de94d의 격리 targeted frontend lint/typecheck·client384개·web build와 npm run test:browser:clipboard가 통과했다. 전체 npm run check는 진행 중이며 일반 full browser/CI 통과나 P33 완료는 아직 주장하지 않는다. P33은 계속 in_progress다.

## P33c 단일 배치의 닫힌 graph fragment Cut 후보 인계

- Cut fragment는 기존 native copy 결과에 source placement 정확히 하나·crossing bond 없음·copied atom/bond를 가리키는 Scene reference 없음 조건을 추가한다. 선택 bond의 끝점도 copied atom에 포함하므로 Cut은 해당 원자 전체를 지우며 bond만 지우는 명령이 아니다. Copy의 induced boundary 동작과 기존 stereo/enhanced group 거절은 유지한다.
- 별도 Cut to clipboard 클릭에서 plain-text write를 직접 시작하고 그 promise를 edit queue에서 기다린다. write 실패/불가이면 deletion request가 없다. 성공 뒤 source snapshot/revision·document·service generation이 준비 때와 정확히 같아야 frozen copied atom ID에 delete_atoms 하나를 보낸다. 수동 text 선택/복사에는 삭제 권한이 없다.
- OS clipboard와 document 삭제는 하나의 원자적 transaction이 아니다. write 뒤 거절이면 copy만 남고 Cut 삭제는 없으며 이전 clipboard 복원·자동 paste-back을 하지 않는다. document Undo/Redo만 기존 ID·selection을 복구하며 clipboard는 바꾸지 않는다. 미확정 삭제는 동일 request ID/body/process로만 확인하고 확인 중 clipboard를 다시 쓰지 않는다. service restart/terminal conflict는 명시 reload/reconcile, old-process held success는 generation guard를 따른다.
- 기존 P33a/P33b 실행 근거를 새 Cut 검증으로 재사용하지 않는다. fb72ee9의 격리 targeted frontend lint/typecheck·client395개·web build와 dedicated clipboard browser가 통과했다. 전체 npm run check는 진행 중이며 full browser/CI 통과나 P33 완료는 주장하지 않는다. P33은 in_progress다. crossing boundary·여러 source placement·scene clone·외부 clipboard format·전역 Ctrl/Cmd+X는 미구현이다.

## P33d 명시 MOL-text clipboard bridge 후보 인계

- 기존 MOL/SDF panel의 V2000/V3000/Auto와 loss-consent export를 거친 MOL 전체 도면 text에 별도 clipboard dialog를 연결한다. transient 선택 fragment가 아니며 기존 first-placement projection과 손실/거절 규칙을 유지한다. 준비 후 직접 Copy to clipboard 클릭 또는 Select MOL text/read-only text 수동 복사를 제공하며 backend await 뒤 자동 write를 하지 않는다.
- Import MOL text 열기는 빈 form이며 Read clipboard 클릭이나 수동 입력 뒤 Preview MOL text 때만 local service에 보낸다. UTF-8 200 KiB, format mol·record1만 받고 형식 추측은 없다. counts와 모든 losses를 보고 별도 import 확인이 정확한 source bytes·destination snapshot/revision·service generation·preview digest에 동의한다.
- 기존 MOL import의 단일 destination placement·좌표 변환·fresh IDs·live selection·history 동작을 유지한다. native Paste offset/동일-style 조건/새 대상 자동 선택을 추가하지 않는다. 미확정 import는 native Cut/Paste와 같은 immutable request/body/process 회복 gate를 사용하고 MOL panel에서 Check MOL import outcome/명시 reload를 제공한다. 지연 old-process success는 generation guard로 막으며 확인 중 clipboard를 다시 읽거나 쓰지 않는다.
- 기존 파일 입력/download는 유지하며 SDF·SMILES·CDXML/CDX·HTML/custom MIME clipboard·external Cut·scene clone·global shortcut은 추가하지 않는다. P33은 in_progress다. 새 client/browser 회귀는 작성 중이며 이 작업에서는 tests/build/browser/lint를 실행하지 않았고 기존 P33a/b/c 근거를 P33d 통과로 세지 않는다.

## P33e graphic-only native scene forest backend 후보 인계

- `document.clipboard_scene_copy/paste`를 별도 backend 연산으로 추가한다. object-only outermost 선택을 source paint order의 forest로 복사하고 group child order·graphic 두 점·내부 object reference를 보존한다. self/cyclic directed reference는 허용하고 containment cycle·공유 child는 거절한다. 외부 owner의 incoming ref는 source에만 남고 copied owner의 outgoing/graph ref는 전체 거절한다.
- molecule instance(하위 포함)·명시 atom/bond·empty/unknown 선택·child 두 개 미만 group은 거절하며 flatten/dummy object/chemistry clone은 없다. 엄격한 version2 kind graphics data-only payload는 roots/children만 containment를 담고 모든 필드가 필수다. 64KiB·정확한 settings·finite offset·실제 object+reference 500-command와 기존 object/depth/reference/ID/좌표 한도를 검사한다.
- paste는 source root 순서를 page 끝에 붙이고 fresh object IDs로 모든 내부 reference를 remap한다. selection-after는 새 roots이며 mixed selection-before·Undo/Redo를 보존한다. graph/stereo/instance/위치는 바꾸지 않아 여러 placement destination도 받는다. 전체 candidate와 mapping을 commit 전 확인하며 replay mapping은 현재 번호가 아닌 원래 응답의 roots/children에서 복구한다. 루트 painting order와 숫자 ID 순서는 다를 수 있다.
- 카탈로그는 연산35개·기본 실행25개이며 transaction sub-operation46개(명령35/capability11)는 그대로다. 격리 targeted domain10·integration6·operations11·codec13 및 scoped clippy가 통과했고, 후속 signed-zero replay 비트 바인딩 수정의 회귀·scoped clippy도 통과했다. 두 conformance 사례의 scene.objects 기대 배열을 DFS paint order로 바로잡은 뒤 clean isolated suite30은109/109 passed(accept79/reject30, failed0/not_run0)이며 [export 보고서](verification/conformance-report.json)에 scene forest/history·atomic refusal 두 사례를 포함한다. 전체 check/browser/CI나 P33 완료를 주장하지 않는다. P33f가 아래의 웹 scene clipboard 후보를 더하며 scene Cut은 P33j에서 제공하며 molecule instance clone·외부 scene format은 미구현이고 P33은 in_progress다.

## P33f 명시 graphic forest clipboard 웹 후보 인계

- 별도 Scene graphics clipboard의 Copy graphics/Paste graphics 대화상자를 P33e version2 graphics 연산에 연결한다. graph/MOL dialog와 자동 형식 추측을 섞지 않는다. Copy는 누른 문서·전체 선택·service generation을 잡고 기존 queue의 최신 snapshot에서 빠진 대상을 전체 거절한다. 혼합 graph/placement 선택을 걸러 복사하지 않으며 active placement는 필요 없다.
- 읽기 전용 prepare 뒤 별도 Copy to clipboard 클릭에서 browser write를 직접 시작한다. Select native graphics text와 read-only textarea는 수동 대안이다. Paste 열기는 clipboard를 읽지 않고 Read clipboard/수동 입력 뒤 별도 제출만 local service에 보낸다. UTF-8 64KiB를 자르지 않고 제한하며 offset은 각 축 destination bond length 한 개 pt로 시작한다.
- paste의 text·offset·document·mixed selection-before·service generation은 제출 때 고정하고 queue 실행 때 최신 revision을 쓴다. 여러 destination placement를 받으며 page 끝 새 roots를 선택한다. Undo/Redo는 기존 mixed 선택/새 roots를 복구한다. client는 전체 forest/내부 refs·fresh mapping·translated geometry·root/child order와 graph/stereo/instance/기존 scene 불변을 확인한다. wire objects 배열의 나열 순서와 paint order는 구별한다.
- scene_paste는 기존 graph Cut/Paste·MOL import와 미확정 mutation gate를 공유한다. lost/malformed reply는 동일 request/body/process만 확인하고 후속 document queue action을 잠근다. Check graphics paste outcome은 clipboard를 다시 건드리지 않는다. restart/old-process held success/terminal replay conflict는 명시 reload로 reconcile하며 새 process에 재전송하지 않는다.
- dialog 종료/문서 전환은 임시 text와 지연 UI callback을 폐기하되 미확정 시도 추적은 유지한다. background read·payload logging/storage·custom MIME·global shortcut·molecule clone·외부 scene format은 추가하지 않았다. 이 Copy/Paste slice 뒤 P33j가 scene Cut을 제공한다. parent-run 격리 targeted lint/typecheck·전체 client444개·web build 및 npm run test:browser:scene-clipboard가 통과했다. 새 graphics browser command를 CI browser job에 연결했지만 그 CI 실행·전체 npm run check·일반 browser 성공·P33 완료는 주장하지 않는다. 기존 slice 실행 근거를 새 웹 근거로 세지 않으며 P33은 in_progress다.

## P33g 명시 SMILES text clipboard bridge 후보 인계

- 기존 SMILES panel에 Read clipboard·Select written SMILES·Copy to clipboard를 더한다. 읽기/쓰기는 각각 명시 클릭에서 browser API를 직접 호출하며 panel 열기는 접근하지 않는다. 수동 입력/복사는 유지하고 Read는 source field만 채우며 Preview 때만 service에 보낸다. 16KiB UTF-8, 원문 보존과 기존 CX/ignored-source 규칙을 따르고 trim/split/형식 추측은 없다.
- 내보내기는 선택 fragment가 아닌 전체 chemical graph이며 recorded 기본·canonical 선택·기존 stereo loss consent와 model 표시를 유지한다. 준비된 결과만 직접 쓰며 style/source snapshot/service 변경은 해당 결과/동의를 무효화한다. 지원 grammar·과학 모델은 넓히지 않는다.
- typed/clipboard SMILES import 모두 기존 document에 append하며 새 문서를 만들지 않는다. 단일 배치·기존 atom/graphic 아래 결정적 배치(P48 S1부터 성분별 P42 배치, 안 되면 격자)·generated_layout 보고·fresh IDs·live selection·기존 history를 유지하고 native offset/새 대상 자동 선택/cleanup을 더하지 않는다. generated layout만으로 새 동의를 요구하지 않고 chemistry/ignored source 손실은 기존 명시 동의 단계를 거친다.
- source/digest/document/revision/acceptance/process를 immutable attempt로 잡고 미확정이면 후속 편집을 잠근다. source 편집으로 old preview가 없어져도 Check SMILES import outcome은 원래 request ID/body만 확인하고 clipboard를 다시 읽거나 쓰지 않는다. restart/held old reply/terminal conflict는 명시 reload/reconcile이다. Native/MOL/graphics panel에 중복 recovery를 표시하지 않는다.
- 새 client/browser 회귀와 기존 full browser SMILES 흐름을 이 경계에 맞춰 작성했다. 이 작업에서는 tests/build/browser/lint를 실행하지 않았으며 기존 P33a–f 근거를 새 웹 변경 통과로 세지 않는다. P33은 in_progress다. shortcuts·external Cut·format guessing·새 layout/chemistry 동작은 없다.

## P35b 작업 인계 (실행 검증 대기)

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- `feat/p35b-caption-font`는 `ba95baa`에서 분리한 후보다. 독립 caption 각 run의
  `weight: normal|bold`, `style: normal|italic` 명시 편집과 script 조합만 추가한다.
  화학 그래프·원자 라벨·Et 약어 의미는 바꾸지 않는다. P35 전체는 진행 중이다.
- native v10 문서·draft·history에 두 필드를 필수로 쓴다. v8–9는 normal로 읽으며
  이전 header에 새 필드를 넣거나 v10에서 필드를 누락/null로 쓰면 거절한다.
  v9 원본 문서·draft도 기존 migration 보존 절차의 대상이다.
- HTTP/CLI의 기존 필드 생략 요청은 normal 기본값으로 받으며 snapshot은 명시한다.
  웹 run controls, SVG ink 측정, replay/Undo/Redo/복구·export 손실 계약을 함께 유지한다.
- 구현자는 cargo fmt와 diff 검토만 수행했다. 빌드·테스트·브라우저·변이 확인·PR 리뷰·CI는
  부모 세션에서 실행해야 한다. [검증기록](verification/p35b-caption-weight-style.md) 참조.

## P35c caption 수평 정렬 후보

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- 최신 `origin/main` c685460 기반 `feat/p35c-caption-alignment` 후보다. 독립 single-line
  caption 전체에 left/center/right를 저장하며 alignment-only 편집은 anchor/run/화학 그래프를
  바꾸지 않는 한 Undo 단계다. 기존 script/bold/italic와 조합하며 UI/HTTP/CLI·save/recovery를 따른다.
- native v11은 current/undo/redo alignment를 필수로 받고 v8–10은 left로 메모리 migration한다.
  old header에 새 필드가 섞이면 history-only에서도 거절하며 원본 document/draft byte를 보존한다.
- SVG y별 chunk를 따로 정렬하지 않고 font 측정에서 앞뒤 공백을 포함한 전체 advance로 x를 옮긴다.
  물리 left/right와 고정 LTR paragraph 정책/RTL 한계, API 생략 시 add/update 모두 left와 구형
  클라이언트의 표시·편집 한계를 CONTRACT.md에 기록했다.
- 회귀를 작성했으며 부모 지시로 이 구현 작업에서는 테스트·빌드·browser·mutation을 실행하지 않았다.
  검증·Codex/독립 리뷰·PR은 후속 gate다. P35 전체 완료가 아니다. `docs/verification/p35c-caption-alignment.md` 참조.

## P35d 후보 인계

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

독립 caption run의 `font`는 null(문서 label_font 상속) 또는 기존 sans-serif/serif/monospace만 받는다.
run별 override는 기존 script/weight/style·정렬·고정 anchor와 조합하며 UI에서 Drawing font로 되돌린다.
원자·Et 레이블·임의 폰트명·size/color·외부 caption roundtrip은 추가하지 않았다.
Native v12는 current/history의 font를 필수로 하고 v1–11은 해당 필드를 금지한다.
v8–11 문서·draft·history를 상속으로 migration하며 읽기 시 미기록과 exact byte archive를 유지한다.
P35는 in_progress. 구현과 회귀만 작성했고 테스트·빌드·브라우저·리뷰는 부모 통합 작업에서 진행한다.
세부 근거: [P35d 기록](verification/p35d-caption-font-family.md).

## P35j 후보 인계

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

문서 label_weight normal/bold(기본 normal)를 기존 settings 경로 전체와 chemical label/Et 렌더링에 연결했다.
normal 400/500은 유지하고 bold 700은 실제 mounted SVG 자연 advance/overhang/수직 ink를 측정하여 trim/fit/hit/selection 공유 레이아웃을 재구성한다.
radical·독립 caption·chemical graph와 검사/계산 모델은 바꾸지 않는다.
native document/draft는 v18 strict이며 v1–17 normal migration/원본 bytes archive와 기존 v16/v17 caption admission 및64 MiB 경계를 유지한다.
이전 graph template/graphics clipboard payload는 weight 누락 시 normal, 명시 null/unknown은 거절하며 새 payload는 명시값을 쓴다.
P35는 in_progress다. 구현 에이전트는 테스트·빌드·cargo check·browser·skill gate를 실행하지 않았다.
검증/리뷰의 실제 결과는 부모 격리 검증 후 갱신해야 한다. [상세 기록](verification/p35j-chemical-label-weight.md).

## 프로젝트와 현재 기준

- 이름: Chemifree. 사용자가 직접 확정했으며 이름을 다시 제안하지 않는다.
- 공개 저장소: https://github.com/EunhakChoi/chemifree
- 스캐폴딩·설계 기준 커밋: 90f2b99([CI](https://github.com/EunhakChoi/chemifree/actions/runs/40362091650)), 인계 문서 007a185.
- 그 이후 첫 수직 기능(문서 생성 → 원자·결합 편집 → Undo/Redo → 저장 → 다시 열기)을 구현했고, 이어서 저장·복구 보강(프로세스 간 저장 잠금, 복구용 자동 저장, 비정상 종료 후 복구, 사본으로 저장)과 저장 피드백(실패 사유, 대기 상한, 응답을 잃은 요청의 결과 확인)을 더했다. 커밋과 CI 결과는 git log와 GitHub Actions에서 확인한다.
- P20 진행: 제한된 V2000 MOL/SDF를 독립 codec으로 읽고 쓴다. HTTP·CLI 연산과 웹에서 선택 레코드 미리보기, 손실 동의, 원자적 가져오기, 손실이 명시된 내보내기를 제공한다. CTfile 범위·동위원소 표 불확실성·좌표 기반 이중결합 입체 손실·필드 및 크기 제한은 CONTRACT.md를 따른다. 미지원 지시자는 조용히 버리지 않고 거절한다.
- P22 진행: `crates/providers/src/cdxml.rs`, `crates/application/src/operations/interchange.rs`, `crates/application/src/interchange_projection.rs`가 CDXML rich 읽기·쓰기와 손실 미리보기·새 문서 생성을 연결한다. HTTP `POST /api/v1/operations`, CLI `chemifree operations`, 웹 `apps/web/src/components/cdxml-import.tsx`가 같은 Application을 사용한다. 원본과 같은 rich 트리는 BOM을 포함한 원시 바이트를 유지한다. unknown 속성·객체의 참조 안전성은 추정하지 않으며 변경된 opaque 데이터는 명시적 폐기 없이 다시 쓰지 않는다. 해석한 부모에 직접 속한 같은 CDXML namespace의 opaque 객체도 숫자 ID 중복과 알려진 참조를 검사하며, 다른 namespace나 opaque 내부의 ID와 참조가 겹치면 대상 의미를 추정하지 않고 거절한다. 참조 중인 opaque 객체의 폐기로 참조가 끊기면 변경 없이 거절한다. 선택한 화학 객체의 미해석 내용, 위치 누락과 불확실한 dative 방향은 동의 여부와 관계없이 거절한다. `crates/providers/tests/data/cdxml/multi-page.cdxml`과 `scripts/verify-cdxml-xml.py`는 독립 XML 판독으로 그래프·페이지·스타일·Unicode·참조를 비교한다. 일반 장면 렌더링은 후속 범위다.
- P23 진행: `crates/providers/src/cdx/`(raw·read·text·write)가 CDX 28바이트 헤더, 태그 객체·속성, 0xFFFF 확장 길이, 중첩, 문자열·스타일 런, 글꼴·색상 표와 Represents를 공개 명세만으로 읽고 쓰며 CDXML과 같은 공통 문서 트리·`document.import`/`document.export`(format `cdx`)에 연결한다. 바이너리는 JSON에서 정규(canonical) base64 문자열이다(전송 한도: 코덱 1 MiB, HTTP 본문 256 KiB, CLI 요청 1 MiB, 웹 120 KiB). opaque 정책은 CDXML 쓰기와 공유하는 `opaque_policy.rs` 하나이며 P22 CDXML 결과는 `crates/providers/tests/data/cdxml-golden/`으로 고정했다. 알 수 없는 객체·속성은 opaque 바이너리로 보존하고, 알려진 값이 문서화된 범위를 벗어나면 `out_of_range`와 바이트 오프셋으로 거절한다. 문자 인코딩은 추정하지 않는다: 공개 예시로 확인된 코드 페이지 1252↔`iso-8859-1`만 받고, 0x80~0x9F 바이트와 그 밖의 글꼴 문자 집합(미사용 항목 포함)과 Macintosh 글꼴의 비ASCII 텍스트는 거절한다. 쓰기에서 좌표·색·글꼴 크기는 가장 가까운 표현값으로 반올림하고 `precision` 손실로 보고하며, XML 주석·namespace·검증되지 않은 Represents 속성은 `dropped`로 보고한다. 이런 손실은 거절 응답이 보여준 `loss_digest`를 `accepted_losses`로 되돌려 보내야(보여준 손실·출력에 묶인 동의) 내용을 돌려준다. 불투명 바이너리 값은 계약 1의 숫자 배열을 유지하고 읽기의 `compact_bytes`로 base64를 고를 수 있다. 원본과 같은 글꼴 표는 읽은 플랫폼을 유지하고(보고 없음), 원본이 없거나 바뀐 표는 Windows(1)로 쓰며 `font_platform`을 보고한다. 색이 없는 스타일 런은 색 인덱스 0(검정, 모든 문서에 존재)으로, 면이 없으면 일반(0)으로 쓰고 `style_defaults`로 보고한다. 알 수 없는 객체의 속성은 반복돼도 읽은 순서대로 보존한다(알려진 객체의 반복은 `duplicate_property`). 버릴 opaque가 없으면 `discard_opaque`여도 변경 없는 원본 바이트를 그대로 돌려준다. 파일 끝 표지(`00 00`)를 필수로 요구하는 현재 동작은 공개 문서가 필수 여부를 말하지 않아 명세로 검증되지 않았다(docs/INTERCHANGE.md). 점검은 `cdx_reader/cdx_writer/cdx_cross_format` 테스트(절단·변이·400개 시드 교차 스윕), `cdx_operations`, HTTP·CLI 한도 테스트, 적합성 사례 `cdx-binary-interchange`, 독립 `scripts/verify-cdx-semantics.py`다. 한계와 거절 코드는 docs/INTERCHANGE.md의 CDX 절이 기준이다. 반응·괄호·곡선 등 나머지 CDX 객체와 다른 문자 집합은 후속 범위다.
- P16 완료(#80, 병합 후 main CI 통과): `chem.validate`는 `chemifree-valence-3` 정책(P21e에서 `-2`에서 올림: 단원자 이온 Li+·Na+·K+·Mg2+·Ca2+ 추가)으로 제한된 원자가·비정점 수소를 읽기 전용으로 검사한다. 결과는 실제 검사한 문서 snapshot을 포함해 재시작 후 같은 revision에 다른 그래프가 들어와도 웹이 이전 결과를 현재 결과로 보이지 않게 한다. query·미상 결합과 지원 밖 원자 상태는 진단한다. 세부 범위는 CONTRACT.md를 따른다. 아래 P09/P10 설명은 당시 기록이다.
- P41 진행(첫 납품: `chem.aromaticity_convert`만, 로드맵 상태 `in_progress`): `crates/domain/src/budget.rs`(`Interrupt`·`Interrupted`·`Budget`·`CancelFlag`)와 `aromaticity::conversion_commands_with`가 협조적 중단 지점을 둔다. 중단은 `Err`로만 나타나며 부분 결과나 다른 결과를 만들지 않는다(`crates/domain/tests/aromaticity_interrupt.rs`가 모든 지점에서 확인). `Documents::convert_aromaticity`는 세션 잠금 아래에서 revision을 확인하고 그래프만 복사한 뒤 잠금 밖에서 계산하고, 다시 잠가 revision을 재확인한 뒤 적용한다(계산 중 편집이 있었다면 `revision_conflict`, 자동 재계산 없음). 요청 `time_limit_ms`(기본 5초, 최대 8초, `ComputeLimits`)가 지나면 `time_limit`(`details.limit_ms`만, 경과 시간 없음), 호스트가 중단하면 `cancelled` 진단이며 둘 다 문서를 바꾸지 않고 재생 기록도 남기지 않는다. HTTP는 연결 끊김으로 취소하며(`apps/api/tests/http_disconnect.rs`가 취소 없이는 실패함을 확인), CLI는 마감 시간만 쓴다. 중단은 다음 점검 지점에서 반영된다(진입, 고리계마다, 융합계의 육원환 선택에서 결합마다, 켈레 탐색 1,024단계마다, 결과를 적용하기 직전 세션 잠금 아래 한 번 더). 그래프 복사·고리 인식·한 계 안의 할당·명령 생성에는 점검 지점이 없고 문서 상한(원자 2,000·결합 4,000)이 이를 묶는다(디버그 빌드 최대 약 16 ms 측정). 결과를 잠금 아래에서 커밋한 뒤에는 연결이 끊겨도 편집이 유지된다. 요청 `time_limit_ms`는 재생 비교에 포함되어, 완료된 요청과 같은 `request_id`에 다른 한도를 주면 `request_id_reused`다(중단된 시도는 기록되지 않아 다른 한도로 다시 요청할 수 있다). `ComputeLimits`는 1시간(3,600,000 ms)으로 잘려 '기한 없음'이 되지 않는다. 시계 기반 거절은 기계에 따라 다르다(CONTRACT.md "Computation time limit and cancel"). 동시 계산 수 제한(PR #248): `chem.aromaticity_convert`와 `chem.cip`의 계산은 동시에 min(코어 수, 4)개(호스트 설정 1~64)만 돈다. 슬롯이 없으면 요청의 시간 제한 안에서 기다리고, 그 안에 못 얻으면 기존 `time_limit`(`details.limit_ms`)로 답한다(새 코드·필드 없음). 호스트가 멈추면(`Application::cancel_computations`, API는 종료 신호에서 호출) 돌거나 기다리는 계산이 모두 `cancelled`로 끝나고 아무것도 바꾸지 않는다. CLI는 변경 없다. 만들지 않은 것(당시 기준이며 aromaticity·identity·substructure·properties는 이후 T0 첫 PR에서 시간 제한·취소를 받았다): 명시적 취소 연산, 작업(job) 자원, 다른 연산의 시간 상한·취소, `chem.validate`·draft 쓰기·열기의 잠금 안 저장소 I/O 이동(CONTRACT.md "Slow storage"가 실제 범위를 적는다).
- P17 진행(#82 부분 납품, 병합 후 main CI 통과): `chem.aromaticity`는 입력 그래프를 바꾸지 않고 고리 블록과 `chemifree-aromaticity-2`의 한정된 해석을 반환한다. `chem.aromaticity_convert`는 지원되는 방향족·Kekulé 표현을 선택한 뒤 하나의 원자적 편집으로 변환하며 실패할 때 입력과 이력을 유지한다. 모델 범위와 제한은 CONTRACT.md를 따른다.
- P21 선행 보완 P21a(#91로 병합됨. 방향족 모델은 SMILES 구현에서 바꾸지 않았다): 방향족 모델을 `chemifree-aromaticity-2`, 화학 동일성 모델을 `chemifree-chemical-graph-2`로 올렸다. (1) 포화 원자가 섞인 융합 블록(테트랄린·인단·인덴·1,3-벤조디옥솔·인돌린·플루오렌)은 더 이상 비방향족이 아니라 `unsupported`/`fused_partially_aromatic`이며 Kekulé와 방향족 표기가 같은 분류를 받는다. 공액 고리가 없는 블록(노르보르넨·α-피넨)은 `non_aromatic`이다. (2) 고리 원자 역할은 한 함수에서 정하며 Kekulé 고리 질소의 수소는 원자가 모델(당시 `chemifree-valence-2`, 현재 `-3`)이 추론한 개수를 쓴다(피롤형). 방향족 결합 표기의 `n`은 수소를 명시하지 않으면 피리딘형이며 이는 의도된 비대칭이다(수소를 적지 않은 피롤은 Kekulé에서는 방향족, 방향족 표기에서는 비방향족·동일성 거절이므로 가져온 방향족 파일에는 `[nH]`가 필요하다). 고리 원자는 포화 여부와 관계없이 지원 표(C 4, C+·C- 3, N 3, N+ 4, N- 2, O·S 2)의 총 원자가만 허용하며 라디칼·카벤(`radical_state`)과 초원자가 N·S(`valence_not_in_model`)는 Kekulé·방향족 표기 모두 `unsupported`이고(원자가 모델은 수소 개수만 제공), 방향족 후보 고리는 이중·방향족 결합을 지나는 공액 회로가 있어야 한다(단일 결합으로만 이어진 공여 원자 고리는 `not_conjugated`, 인접한 공여 원자는 전자 수가 4n+2가 아니면 비방향족 `electron_count`(1,2-디티인 8전자), 4n+2이거나 융합 블록이면 `adjacent_donors`이다. 중성 N이 단일 결합 둘과 명시한 수소 0이면 포화 원자처럼 공액에 참여하지 않아, 남은 공액 회로가 없으면 그 블록은 `non_aromatic`(`not_conjugated`)이다). (3) 방향족 변환은 문서 전체 단위로 거절하며(한 계가 `unsupported`면 변환 불가, 이전에는 분리된 벤젠만 변환됐다), 피롤형 질소에 수소(`specified` 1)를 같은 편집에서 명시하고 Kekulé 변환은 추론값과 같고 0보다 큰 중성 질소의 수소만 `inferred`로 되돌린다(전하 질소·명시 0은 유지). 변환은 최대 500개 명령(바뀐 결합 + 질소 수소 갱신)이며 넘으면 일반 트랜잭션 오류 대신 이유 `conversion_command_limit`로 거절한다. 변경 기록·재현 방법은 `docs/verification/p21a-aromaticity-changes.md`에 있다. 규칙의 원문은 CONTRACT.md의 "Ring and aromaticity interpretation"이다.
- P21 진행(#96 병합): `crates/application/src/smiles.rs`(포트·오류 코드 표), `crates/providers/src/smiles/`(reader·emit·writer·tables·analysis), `crates/application/src/operations/smiles.rs`가 OpenSMILES 부분집합을 읽고 쓰며 `document.import`/`document.export`(format `smiles`)로 HTTP·CLI·웹 `smiles-panel.tsx`에 연결한다. 읽기는 분기·고리(`0`–`9`, `%nn`)·단절·동위원소(앞자리 0 허용, 0과 999 초과 거절)·전하(`+0` 허용, 도메인 `MIN_CHARGE`~`MAX_CHARGE`)·수소·방향족을 지원하고, 한 번에 가져오는 명령 한도(원자+결합 500, 입력 16 KiB, 분기 깊이 64)를 읽는 동안 지킨다. 공백은 문자열을 끝내며 이후 텍스트는 `ignored_text` 손실로 보고한다. 방향족 소문자 원자 사이의 지정 없는 결합은 고리일 때만 방향족이고 아니면 단일이다. 괄호 원자의 수소·라디칼은 공유 원자가 모델(`chemistry::assess`)에서 얻고, 하나로 정해지지 않으면 라디칼을 `unknown`으로 기록하고 `radical_state` 손실을 보고한다. 모델이 나열한 단원자 이온(Li+·Na+·K+·Mg2+·Ca2+·F-·Cl-·Br-·I-)은 손실 없이 읽히므로 `[Na+].[Cl-]`는 동의 없이 가져오고 두 쓰기 모두 `[Na+].[Cl-]`를 낸다. 입체(`@`, `/`, `\`)·`*`·`$`·`%(nnn)`는 구체적 코드로 거절한다(입체는 후속). 점 `.`은 `(` 바로 뒤에는 올 수 있지만(`C(.C)C`) `(`는 점 바로 뒤에 올 수 없다(`C.(C)C`는 `branch_without_atom`). 모델이 정하지 못하는 수소 개수(비정상 원자가 원자)는 추측해 쓰지 않고 괄호가 필요하면 `hydrogens_not_writable`로 거절한다. 쓰기는 기록 순서(첫 원자에서 문서 순서로 깊이 우선, `atom_order`가 실제 순서. 분기 중첩이 64를 넘는 번호 순서면 원자마다 가장 깊은 자식이 사슬을 이어 깊이를 최소로 하며, 한도 안의 문자열은 바뀌지 않는다)와 canonical(`chemifree-smiles-canonical-1`, `chemifree-chemical-graph-2`에 묶임)이며, 두 방식 모두 같은 reader로 되읽어 원자·결합·수소·라디칼이 같을 때만 문자열을 반환한다. canonical이 문자열을 되읽어 다시 하는 탐색이 한도에 닿으면 `readback_mismatch`가 아니라 `canonical_limit`이다. canonical 문자열은 Chemifree 자체 형식이며 RDKit 등 다른 도구의 canonical SMILES와 호환되지 않는다. canonical은 원자가 모델 밖 원자(금속 `[Fe]`, 모델이 나열하지 않은 이온 `[Na+2]`), 상태가 정해지지 않는 라디칼, 수소 미상, query, dative·unknown 결합, 모델이 분류하지 못하는 방향족계(테트랄린 등 부분 포화 융합계)를 `canonical_unsupported`로, 128원자 초과를 `canonical_limit`로 거절하고 doublet 라디칼(`[CH3]`, `[OH]`)은 canonical 문자열을 가진다. 일반 쓰기는 모델 밖 이온·금속을 괄호 원자로 쓰고 수소·라디칼 가정을 동의가 필요한 손실(`hydrogen_assumption`, `radical_assumption`)로 보고하며, attachment point는 거절하지 않고 동의가 필요한 `attachment_points` 손실로 버린다. 가져오기는 CTfile과 같은 미리보기→동의→원자적 커밋(`operations/import.rs` 공유)이며 `accept_loss`는 동의가 필요한 손실(`radical_state`, `ignored_text`, `atom_class`)이 있을 때만 요구한다. 위치는 기존 원자와 선·사각형·화살표 끝점의 아래(그룹은 범위가 없다)에 만들고 `generated_layout`으로 보고한다. P48 S1부터 연결 성분마다 P42 배치를 쓰고, 배치가 거절한 성분은 입력 순서의 격자에 두며 `layout_not_covered`로 보고한다. 괄호 원자의 수소 개수는 `H` 또는 `H`+숫자 한 자리이고 두 자리는 `invalid_hydrogen_count`다. 웹 가져오기 응답이 유실되면(결과 불명) typed/clipboard 입력 모두 source·preview digest·document/revision·동의 여부·service process를 고정한 immutable attempt를 유지한다. Check SMILES import outcome은 원래 request ID/body만 확인하며 후속 document 변경과 새 import를 잠근다. source를 바꿔도 예전 preview와 무관하게 결과 확인을 유지하고 clipboard를 다시 읽거나 쓰지 않는다. 재생된 정상 consent 거절은 불확실성을 해제해 별도 명시적 동의 요청을 허용한다. 같은 request ID/body의 확인은 커밋된 응답을 돌려주며 중복 import를 하지 않는다. restart·held old-process success·terminal replay conflict는 새 process로 재전송하지 않고 명시 reload/reconcile한다. 동의가 필요한 내보내기는 CDX와 같은 `loss_consent_required`·`loss_digest`·`accepted_losses` 봉투를 쓴다. 웹 `sameConversionSnapshot`은 JSON 값 비교다(값이 `undefined`인 키는 없는 키와 같고 `null`은 없는 키와 다르며, 깊이 64를 넘는 값은 같다고 하지 않는다). 패널은 도면이 바뀔 때마다 결과의 snapshot 객체당 한 번만 비교한다. 미구현(P21 당시): 입체, query/반응 SMILES, CXSMILES, InChI, 구조 배치. P29c가 `@`·`@@` 읽기와 CXSMILES 그룹 읽기를 더했다(아래 P29c 항목). 검증: `providers` 테스트(`smiles_reader/writer/properties`: 오류 위치·코드, 시드 퍼징, 쓰기→읽기 속성, 코퍼스 순열·표기·고정점 불변), `application` 테스트(`smiles_operations`, `format_wording`, `smiles_doc_claims`: CONTRACT.md 표·예시·거절 목록을 코덱과 대조), 브라우저 smoke `smiles_panel`, RDKit 2022.03.2 Python 비교 `scripts/verify-smiles-rdkit.py`. 세부 규칙·코드 표는 CONTRACT.md "SMILES"를 따른다.
- P24 진행(#98 병합, 후속 브랜치 `feat/p24c-query-followups`): `crates/domain/src/substructure.rs`(matcher), `crates/application/src/operations/substructure.rs`(연산·코드 표 `MATCH_CODES`), `apps/web/src/components/substructure-panel.tsx`가 `chem.substructure`를 HTTP `POST /api/v1/operations`, CLI `chemifree operations`, 웹 "Substructure search"에 같은 `Application::execute`로 연결한다. 읽기 전용이며 `{query_document_id, target_document_id}`(같은 문서 가능)로 질의 도면의 모든 원자 배정(대칭 포함: 벤젠 in 벤젠 12, 프로판 in 프로판 2)과 그에 따른 결합 대응을 두 snapshot·`chemifree-substructure-1`·`chemifree-aromaticity-2`와 함께 돌려주고, 요청 ID를 재생하지 않고 그때의 도면을 다시 검사한다. 비교 규칙: 원소 또는 질의 원자의 원소 집합(`*`는 명시 수소 포함, `A`는 수소 제외, `Q`는 탄소·수소 제외, `X`는 17족, 부정 목록은 수소 포함), 질의 원소 원자의 0이 아닌 전하와 명시한 동위원소만 조건(전하 0은 조건 없음이라 하전 원자도 맞고 "중성만"은 표현할 수 없다), 결합은 방향족 모델 2가 읽은 유효 종류(Kekulé와 방향족 표기가 같고 Kekulé 단일 결합이 방향족이면 단일 질의 결합과 맞지 않는다). 수소 개수·상태, 라디칼, attachment point, 위치는 조건이 아니고 명시된 수소 원자는 일반 원자로 접지 않는다. 질의의 dative·unknown 결합, 모델이 읽지 못하는 고리계(이중·방향족 결합 포함: 질의 원자·결합이 든 고리, 방향족 고리 원자에 붙은 단일이 아닌 결합, 부분 포화 융합계)는 `match_unsupported`(`side`·`reason`: 모델의 reason 또는 matcher 고유 `query_dative_bond`·`unknown_bond`·`query_bond`·`target_query_atom`·`aromatic_bond_outside_ring`, 질의 원자에 전하·동위원소가 있으면 `query_atom_charge`·`query_atom_isotope`: 도면은 기록하지 못해 도메인 라이브러리로 만든 그래프에서만 닿으며 무시하지 않고 거절한다)로 거절하며, 이중·방향족 결합이 없는 고리계는 방향족일 수 없어 모델이 분류하지 못해도 그린 대로 읽는다. 대상은 어떤 대응이 읽을 수 없는 항목에 기대는 경우에만 거절하며, 검색을 끝까지 수행한 뒤 그런 대응이 하나라도 있으면 거절하고 대상 원자 ID(없으면 결합 ID)가 가장 낮은 판단 불가 항목과 그 reason을 알려 주므로 원자 순서·탐색 순서와 무관하다(검색이 끝까지 수행될 때. 알려진 거절이 한도보다 우선한다: 한도가 검색을 끝냈어도 그때까지 닿은 완전한 배정 중 판단 불가에 기대는 것이 있으면 `match_unsupported`이고 1,001번째가 될 배정도 읽은 뒤 한도를 알리며, 판단 불가 대응도 1,000개에 센다. 한도로 중단된 검색은 어느 배정에 닿았는지가 그리기 순서에 따라 달라서 거절이냐 한도냐와 거절이 지명하는 항목이 같은 도면의 번호 매김마다 다를 수 있다. 테트랄린·인단·인돌의 벤젠 고리를 `complete`/0으로 답하지 않고 거절하며 RDKit은 이를 찾는다). 만족할 수 없는 술어는 `query_unsatisfiable`이지만 도면은 그런 상태를 기록하지 못해(목록 1–10개) 도메인 라이브러리 테스트에서만 닿는다. 대상·질의의 방향족성 읽기(perception)는 단계·훑기 한도에 세지 않지만 모델·문서의 상한으로 묶인다: 문서는 2,000원자·4,000결합, 고리계는 128원자 초과면 읽지 않고(`system_limit`), 방향족 결합이 기록된 고리계마다 Kekulé 배정 100,000단계(`search_limit`), 고리계 찾기는 예산 없는 한 번의 깊이 우선 탐색이다. 그래서 "검색은 한도로 묶인다"는 검색 자체를 뜻하고 새 한도는 두지 않았다. 한도는 질의 64원자(`query_too_large`), 탐색 2,000,000단계, 훑어 본 후보 항목 20,000,000개(`scanned_candidates`: 후보·이웃 목록의 항목을 건너뛰든 시도하든 한 번씩 세어 단계가 세지 않는 작업까지 대상 크기와 무관하게 묶는다), 대응 1,000개이며 모두 `match_limit`(부분 목록 없음)이다. 빈 답은 질의 원자를 배정할 방법이 없다는 완전한 답일 뿐 대상을 끝까지 읽었다는 뜻이 아니다(후보가 없는 질의 원자가 있으면 고리를 읽기 전에 끝나므로 같은 대상이 한 질의에는 거절, 다른 질의에는 빈 답이 된다). 이중·방향족 결합이 있는 고리계 안의 질의 결합(`any`·목록)은 모델이 읽지 못해 항상 `unsupported_ring_bond`(질의 쪽)로 거절하며 와일드카드 고리 결합의 가장 흔한 쓰임을 막는 모델의 한계이고 우회하지 않는다. 단계는 원소·결합 수 prefilter를 통과한 비어 있는 대상 원자를 앞서 배정한 원자와의 결합에 대해 시도한 횟수이고(목록을 훑는 일은 단계가 아니라 훑어 본 항목으로 센다) 그리기 순서에 따라 달라질 수 있으며, 결합 없는 질의 원자는 곱으로 늘어 단계보다 대응 한도에 먼저 닿는다. 방향족 계 안에서 그려진 단일·이중·방향족 결합은 모델이 그려진 패턴(전체 방향족 결합 또는 완전한 Kekulé 패턴)을 확인했을 때만 방향족으로 읽고, 방향족 결합과 다른 결합이 섞인 고리는 `mixed_ring_bonds`로 거절하며 어느 쪽으로도 정규화하지 않고, 모델이 비방향족이라 한 고리는 그려진 종류를 유지한다. 고리·치환기 수·차수·수소 개수·입체 조건은 도면에 기록할 수 없어 제공하지 않고 새 기록 상태가 필요하다. 웹 패널: 결과는 검색한 두 snapshot에 묶이고 서버가 돌려준 모든 대응의 모양을 클라이언트가 다시 확인하며(원자마다 한 쌍, 서로 다른 대상 원자, 결합이 두 원자의 상 사이에 있음; 구조 확인일 뿐 원소·결합 종류가 질의를 만족하는지는 다시 검사하지 않으며 그것은 서비스의 몫이다), 이 도면(`sameConversionSnapshot`: 키 순서와 무관한 전체 비교)이나 서비스 세대가 실제로 바뀐 때, 그리고 검색 뒤에 불러온 문서 목록에서 다른 도면의 revision·원자 수·결합 수가 검색한 snapshot과 다를 때(목록을 새로고침해야 알 수 있고 목록에 없는 도면은 판단하지 않음)만 "오래됨"을 표시한다. 각 결과는 검색한 역할(질의/대상)과 다른 도면 ID를 기록해 보여 주고, 다른 도면 선택과 역할(질의/대상)은 현재 문서가 바뀌면(사본 열기 등) 처음 상태로 돌아가며 실행 중인 검색은 개수가 아닌 순번으로 추적해 컴포넌트를 떠난 검색이 상태를 어긋나게 하지 않으며 실행 중 표시는 문서별이라 한 문서의 검색이 끝나지 않아도 다른 문서에서 검색할 수 있고 늦게 온 결과는 그 문서에 저장된다(저장·목록 새로고침·선택 변경은 결과를 지우지 않음). 편집 뒤에 도착한 응답은 버리지 않고 오래된 것으로 표시하며, 거절·한도·서비스 재시작은 패널 자체 오류 영역에 snapshot과 함께 보이고, 결과는 문서별로 패널이 열려 있는 동안만 보관한다(문서를 닫으면 사라짐). 읽기이므로 결과를 알 수 없는 커밋 상태는 없고 실패하면 다시 검색한다. 검증: `domain` 테스트 `substructure`(의미·거절·한도·최대 크기 2,000원자·무작위 비교: 완전 열거와 대조), `application` 테스트 `query_operations`(공유 fixture 71개, 읽기 전용, 카탈로그, 요청 변형 퍼징)와 `substructure_doc_claims`(CONTRACT.md 표·숫자 대조), 적합성 사례 2개, 브라우저 smoke `substructure_search_panel`, 클라이언트 검사 6개, RDKit 2022.03.2 Python 비교 `scripts/verify-query-rdkit.py`(fixture마다 기대 결과 명시. 수동 실행이며 `npm run check`와 CI 밖이고 fixture 범위를 넘는 동등성은 주장하지 않는다. 실행 방법: RDKit 2022.03.2 Python과 빌드된 CLI로 `python -I scripts/verify-query-rdkit.py target/debug/chemifree`, fixture·matcher 규칙·방향족 모델을 바꿀 때마다 실행). 조회 실패 응답은 snapshot이 없어 `document_revision`이 null이다(어느 문서의 revision도 말하지 않는다). 미구현: 고리·차수·수소 개수 조건, 입체, 질의 SMILES, 반응 질의. 규칙·코드 표는 CONTRACT.md "Substructure matching"을 따른다.
- P25a-2b(#111 병합): 입체 쓰기 쪽이다. `set_bond_mark`·`set_atom_configuration`·`set_bond_configuration`(HTTP·CLI·연산 계약 1 공통, `null`은 해제이고 키는 필수, 슬롯은 원자 ID·`$N`·`implicit_hydrogen`·`lone_pair`)이 결합 입체 표시와 명시된 입체 배치를 설정·해제하고, 스냅샷의 `bonds[].mark`와 `stereo`로 읽는다. 쓸 때 표시와 배치는 서로 검증하지 않고 어느 쪽 명령도 다른 쪽을 건드리지 않는다(마크를 읽는 도출 명령 `set_configuration_from_drawing`만 아래 a3a에서 처리 대상의 기록을 덮어쓴다). 거절은 `invalid_command`와 닫힌 `reason` 목록(`stereo_mark_bond_order` 등 7개, 이 중 `stereo_record_invalid`는 저장 데이터용이며 명령이 만들 수 없다; 이전 이름 `stereo_conflict`는 설명자와 그림 사이의 나중 충돌을 위해 비웠다)으로 한다. 이웃이 바뀌면 배치가 자동으로 해제되고 변경 응답의 항상 있는 `notes`가 알리며(`dropped`/`stereo`), 응답은 `notes`가 있을 때만 `partial`이고 Undo가 되살린다. 표시·배치가 있는 결합의 차수 변경과 그런 방향족성 변환은 `command_index` 없이 통째로 거절한다. 웹은 문구 안내를 했고 그리기 도구는 P25b-1이 더했다(아래). 구현 단계에서 `StereoView`가 fallible이 되었다. 미구현: 아래 a3a의 배치 읽기와 a3b의 일관성 검사를 뺀 나머지다(`chem.validate`의 입체 검사(없음, 비교는 별개 연산 `chem.stereo`), 거울상/뒤집기 명령, 쐐기 도구와 그리기(P25b-1에서 완료, 아래), CIP(P26), 그룹(P27), 형식 입출력(P29)). 증거: 적합성 사례 `stereo-*` 11개, 대기 3개.
- P25a-3a(a3a-1 #112, a3a-2 #114 병합): 도면에서 입체 배치를 읽는다. `crates/domain/src/stereo_drawing.rs`의 순수 함수(`Drawing::derive_center`·`derive_double_bond`, `fourth_position`)가 마크와 한 장면 인스턴스의 위치에서 중심의 `turn`이나 이중결합의 `same_side`/`opposite_sides`를 읽고(wavy·crossed는 `unknown`), a3a-2의 명령 `set_configuration_from_drawing { atoms?, bonds?, instance? }`(HTTP·CLI·연산 계약 1 공통)이 그 결과를 일반 입체 표로 저장한다. 목록이 없으면 마크가 가리키는 중심(쐐기·해시의 좁은 끝 또는 wavy 결합의 끝이면서 이웃이 3–4개인 원자)과 crossed 이중결합만 대상이며, 구조적으로 불가능한 항목은 알림 없이 건너뛰고 응답도 건너뛴 항목을 나열하지 않는다(보고는 a3b의 `chem.stereo`가 한다: 좁은 끝이 중심이 될 수 없는 쐐기·해시는 `mark_narrow_end_not_a_center`, 모델이 담을 수 없는 crossed 결합은 `drawing_not_derivable`). 이 범위에서 일어나는 원인은 말단·query·이웃 5개인 원자의 좁은 끝(애초에 범위에 없음)과, crossed 이중결합의 `stereo_geometry_unsupported`(양 끝 어디든 누적 이중·삼중결합)·`stereo_reference_invalid`(한 끝의 다른 이웃이 3개 이상)이며 `stereo_center_unsupported`와 `stereo_double_bond_required`는 목록 없이는 나올 수 없다. 그 밖에 도면이 정하지 못하는 항목이 있으면 명령 전체를 거절한다. 목록이 있으면 모두 읽혀야 한다. 목록은 `move_atoms`와 같은 방식으로 중복을 합치고(`a1`과 `$0`이 같은 원자여도 하나) 중심 먼저 이중결합 나중, 각각 ID 오름차순으로 처리하므로 실패 항목은 목록 순서가 아니라 가장 낮은 ID로 이름이 붙는다. 이 명령은 처리하는 항목마다 저장된 기록을 도면이 보여주는 값으로 바꾼다(손으로 명시한 배치, `unknown`, 다른 라벨 포함). 마크는 쓰는 시점에 명시한 배치를 막지 않지만 이 명령은 마크를 읽으므로 처리 대상의 명시를 덮어쓰고, 건너뛴 항목과 지정하지 않은 항목은 쓰지 않으며 거절되면 아무것도 쓰지 않는다. 인스턴스는 `move_atoms`처럼 인스턴스가 둘 이상이면 필수다. 같은 상태를 다시 저장하면 `Unchanged`(멱등), `[set_bond_mark, set_configuration_from_drawing]`은 한 번의 Undo이고, 거절은 여섯 이유 `stereo_not_derivable_{no_marks, conflicting_marks, degenerate, coincident_atoms, fourth_position, no_reference}`와 기존 구조 이유다. 프레임·부호(y를 한 번 뒤집고 `D < 0`이 `anticlockwise`=OpenSMILES `@`), 네 번째 위치 규칙(수소 개수, 고립 전자쌍은 중성 N·P·S만, 원자가 모델이 모르는 원자는 거절), 범위는 Chemifree의 선택이며 공개 그림(`F[C@H](Cl)[C@H](Br)I`)과 테스트로 고정했다(CONTRACT.md "Deriving a configuration from a drawing"). 도면 기반 읽기는 요청이 있을 때만 하고 자동으로 하지 않는다. 입체성 판단과 CIP는 없고, 저장 배치와 도면의 비교는 이 명령이 하지 않고 a3b의 `chem.stereo`가 한다. 변환 규칙(`StereoTable::mirrored`, `StereoMark::flipped_over`, `CenterState::turn_for_order`)은 순수 함수와 CONTRACT 규칙으로만 있고 거울상·뒤집기 명령은 없다. 웹은 `Command` 타입에만 추가했고 도구는 없다. 아직 없음: 쐐기 도구(P25b), CIP(P26), 그룹(P27), 형식 입출력(P29). 증거: 적합성 사례 `stereo-set-from-drawing*` 6개.
- P25a-3b(이 PR): 저장 배치와 도면의 일관성 검사다. 읽기 전용 연산 `chem.stereo { document_id, instance? }`(연산 계약 1, HTTP·CLI 공통, 연산 수 26개, `crates/domain/src/stereo_inspection.rs`, `crates/application/src/operations/stereo.rs`, `model_id` `chemifree-stereo-1`)는 저장된 중심·이중결합 기록이 있거나 마크가 가리키는 항목마다 각 장면 인스턴스의 도면이 보여주는 배치와 비교해 `agrees`·`disagrees`·`only_stored`·`only_drawn`·`neither`로 알린다(`instance`를 생략하면 모든 인스턴스, 모르거나 잘못된 값은 `invalid_request`의 `parameters.instance`). 아무것도 저장·재도출·편집하지 않고(응답에 정확한 snapshot, 요청 ID 재생 없음), 결과는 항상 `ok`이며 `partial`이 아니다. 비-원자 슬롯(`implicit_hydrogen`/`lone_pair`)은 한 위치로 보아 라벨이 달라도 일치하고, 라벨 차이는 항목의 `label_differs` 필드로 따로 알린다. `stereogenicity_assessed: false`는 입체성을 판단하지 않는다는 표시이며 목록에 없는 원자·결합은 "문제 없음"이 아니라 "판단하지 않음"이다. 진단은 권고용이다(`drawing_disagrees`, `drawing_not_derivable`, `marks_without_configuration`, `configuration_without_marks`, `mark_narrow_end_not_a_center`, `center_has_aromatic_bond`, `double_bond_substituents_same_side`, `wavy_between_possible_centers`, `drawing_weak_evidence`(`|D|` < 0.1, 상수 `WEAK_EVIDENCE`), 항상 있는 `stereo_not_checked`). 한 응답은 항목×인스턴스 20,000개(`MAX_ENTRIES`)까지이고 넘으면 `instance`를 이름 붙이라는 `resource_limit`이다. 공개 설계가 입체 검사를 `chem.validate`의 `checks`에 두는 것은 인터페이스 제안일 뿐이어서 이 구현은 의도적으로 갈라졌다: `chem.validate`는 원자가만 보고 입체를 읽지 않으며(응답이 입체 유무와 무관), 나중에 `checks`를 넣으면 이 모델에 위임하고 발견마다 자기 `model_id`를 유지한다(CONTRACT.md "Stereo inspection"). `chem.identity`·`chem.substructure`는 여전히 입체를 읽지 않는다. 이 PR에서는 웹을 변경하지 않았고 카탈로그 요약만 "17 of 26 operations run"으로 바뀌었다(도면과 일치 표시는 P25b-2가 더했다, 아래). 아직 없음: 거울상·뒤집기 명령(대량 좌표 변환 명령 필요), CIP(P26), 그룹(P27), 형식 입출력(P29). 증거: 적합성 사례 `stereo-drawn-and-stored-disagree`·`stereo-inspection-only-drawn-label-and-not-derivable`, `domain` 테스트 `stereo_inspection`, `application` 테스트 `stereo_inspection`(필드 집합 고정, 모든 일치 값과 진단 코드, 한도 경계, 변경 없음, `chem.validate` 불변).
- P25b-1(웹 편집기에서 입체 표시 그리기, 서비스·계약 변경 없음, Rust는 `operations.rs`의 주석 한 곳): 결합 종류 묶음에 쐐기·해시 쐐기·물결 항목을 더했다(새 도구·단축키 없음, `hash`의 이름은 공개 명세의 hashed wedge이고 untapered Hash 등은 표현·그리기 대상이 아니다). crossed(공개 명세의 Either)는 결합 인스펙터의 "Drawn mark" 행에서만 설정하고 캔버스 도구는 후속이다. 끌기·클릭이 결합과 표시를 한 트랜잭션(한 Undo)으로 만들고 좁은 끝은 제스처가 시작한 원자이며, 같은 트랜잭션 끝에 `set_configuration_from_drawing`을 붙인다(좁은 끝이 3–4 결합 원소 원자일 때만; 처리 대상의 저장 기록을 덮어쓰며 상태 줄이 대체된 값을 알리고 Undo가 되살린다). 제스처는 의도(`MarkIntent`)만 대기열에 넣고 실행 시점의 최신 문서로 다시 만든다(`buildMark`: Undo로 결합 차수나 원자 결합 수가 바뀌어도 낡은 명령을 보내지 않고, 의도가 가리키는 배치·원자·결합이 사라졌으면 아무것도 보내지 않는다). 이미 같은 표시가 있는 결합 위에 그 표시를 다시 그리면, 저장 배치가 없는 중심이 있을 때만 보내고 아니면 "already drawn that way"라고 말한다. 서비스가 도출 명령이 내는 이유(`stereo_not_derivable_*`, 중심·이웃·이중결합·참조·기하 구조 이유)로 도출 명령(바로 그 인덱스)을 거절하면 같은 리비전에서 표시만 다시 보내 표시를 유지하고 이유를 보인다(`sendMark`); 다시 보내기가 실패하면 그 실패가 편집의 오류다. 표시 있는 결합·원자를 지우면 상태 줄이 표시가 결합과 함께 사라졌다고 말한다. 표시·배치가 있는 결합은 `update_bond`가 거절되므로 클릭 순환·기존 결합 위 끌기·인스펙터 종류 변경이 `set_bond_mark` null·`set_bond_configuration` null을 앞에 붙인다. 그리기 상수(쐐기 폭 4 pt, 해시 간격 2.7 pt, 물결 길이 4·진폭 1.8)는 `geometry.ts`의 `MARK_STYLE` 한 곳이며 공개 명세의 `BoldWidth`·`HashSpacing` 문서 설정(선폭 1, 결합 길이 30 기준) 값을 대리로 쓴 것이고 비례 조절하지 않는다. 문서 형식 변경은 없으므로 CDXML 코덱(P28·P29)이 두 설정을 실어야 한다. 렌더 기하는 공개 명세가 정하지 않아 나머지는 Chemifree의 선택이다(CONTRACT.md "Web editor, how marks are drawn"). 상태 줄은 문서 ID·리비전별이고 `role="status"`다. 증거: `test:client`(순수 함수, 공개 두 중심 도면 포함), `test:browser`(드래그로 쐐기, 한 번의 Undo, 거절 시 표시 유지, 키보드 경로). 미구현: 거울상·뒤집기, crossed 캔버스 도구, 이동·결합 변경 시 저장 배치 자동 갱신(없음), CIP(P26), 형식 입출력(P29). 알려진 기존 한계: 이미 선택된 결합 종류 항목을 다시 눌러도 도구가 결합으로 바뀌지 않는다.
- P25b-2(웹 편집기의 도면과 저장 배치 일치 표시, 서비스·계약·Rust 변경 없음): 마크나 저장 배치가 있는 도면에서 웹이 `chem.stereo`(`{ document_id }`만, `instance` 없음)를 스스로 부른다. 도면을 바꾸는 확정된 변경(원자·결합·표시·저장 배치·위치) 후 300 ms를 기다리고, 요청은 하나만 날아가며 그동안의 변경은 정확히 한 번 더 요청하게 하고, 포인터 제스처 중에는 시작하지 않는다(`CheckScheduler`, 순수 클래스·주입 가능한 타이머, `apps/web/src/editor/stereo-agreement.ts`; 훅 `use-stereo-agreement.ts`). 입체가 없는 도면(`holdsStereo` 거짓)은 요청하지 않는다. 응답은 스냅샷이 화면의 도면과(위치 포함, `samePropertySnapshot`) 같고 현재 서비스 프로세스에서 온 것일 때만 쓰며, 그렇지 않으면 패널이 "Checking the drawing…"(`aria-busy`)이고 링도 행도 그리지 않는다. 응답 검증은 `readStereoInspection`(`stereo-contract.ts`, `hasOnly` 사용)이 하며 스냅샷과의 불일치(저장 쪽, 순서, 이유, 일치 값)를 한 군데라도 발견하면 응답 전체를 거절한다. 결과는 `ok`와 모델 `chemifree-stereo-1`이어야 하고 아니면 첫 진단의 메시지와 "Check again"을 보인다. 이슈 #110(`hasOnly` 완화)은 이 PR 밖이다. 화면: 요약 줄(`role="status"`, "Compared with the drawing: …"), Stereo 패널(`stereo-panel.tsx`; 항목×배치마다 행, "Check automatically" 스위치 기본 켬이며 저장하지 않음, 끄면 "Check now"만 요청한다, 자문 진단은 "Details"에서 서비스가 쓴 그대로 보이고 고정 문장 "Only stored configurations are compared with the drawing. CIP labels describe the stored configuration, not the drawing."가 `stereo_not_checked`를 대신한다; P26c가 바꾼 문장이다, 원래는 CIP를 계산하지 않는다고 말했다), 캔버스 링(`agreement-rings.tsx`; `data-editor-overlay`, 포인터 이벤트 없음, `role="img"`와 이름, 불일치는 실선 destructive, 나머지는 점선 muted, 표시된 배치에만, 낡은 응답에는 그리지 않음). 한 번의 클릭: "Update from drawing"(`disagrees`)와 "Store from drawing"(`only_drawn`)은 그 항목·배치의 `set_configuration_from_drawing`, "Remove stored"(`only_stored`)는 `set_atom_configuration`/`set_bond_configuration` null, "Update all from drawing"은 배치가 하나인 도면의 `disagrees` 행이 둘 이상일 때만 한 트랜잭션이며 모두 한 번의 Undo다. 명령은 실행 시점의 최신 문서로 만들고 항목이 사라졌으면 아무것도 보내지 않고 말로 알린다. 상태 줄이 대체되거나 제거된 값을 말한다("a1: replaced stored clockwise with anticlockwise from the drawing in s1. Undo restores it."). 이 일치 표시 자체는 입체성 판단도 CIP 계산도 하지 않고(CIP 레이블은 P26c의 별도 스위치) "not assessed"라고 쓰며 "no stereo"라고 쓰지 않는다. 이동·결합 변경은 저장 배치를 자동으로 바꾸지 않는다. 증거: `test:client`(검증기와 변조 거절, 공개 두 중심 도면 F[C@H](Cl)[C@H](Br)I, 낡은 응답 규칙, 가짜 시계의 스케줄러, 요약 문장·행·링·버튼 이름, 해결 명령과 상태 문구, 변이 시험), `test:browser`(`stereo_agreement_indicator`: 입체 없는 도면은 요청 없음, 요약 줄·패널 행·링, 응답을 붙잡은 동안 링 없음과 "Checking the drawing…", 한 번 더 요청, Update/Store/Remove/Update all과 Undo, 스위치와 Check now, 실패와 Check again). 미구현: 일치하지 않는 항목의 자동 갱신(없음, 항상 사용자가 누른다), 인스턴스가 둘 이상일 때의 Update all, 거울상·뒤집기, crossed 캔버스 도구, 규칙 4a–5의 CIP(P26d), 형식 입출력(P29).
- P26a-1(도메인 내부 전용, 진행 중이며 P26 완료가 아니다): `crates/domain/src/cip.rs`(와 `cip/`의 `context`·`digraph`·`rank`·`label`)가 저장된 사면체 중심 한 원자의 R/S 레이블 상태(`assigned`·`none`·`unspecified`·`unknown`·`unsupported`, `ambiguous`는 P26a-1에서는 타입에만 있었고 P26a-2가 만든다)를 `label_centers(graph, atoms, Limits, &dyn Interrupt)`로 계산한다. 규칙 1a·1b·2를 각각 digraph 전체에 적용하고(중복 원자, 팬텀 원자, 암시 수소는 H, 고립 전자쌍은 팬텀) 전부 탄소인 중성 방향족계는 mancude(탄소 중복 1개, 기록된 결합 차수 무시)로 읽으며 그 외 방향족계는 확장이 필요할 때 거절한다. 부호는 `turn_for_order([a,b,c,d]) == Clockwise`이면 R 한 줄이다. 작업은 digraph 노드 수로 세며(항목 20,000, 요청 2,000,000, 구간 경계에서만 확인하므로 한 구간만큼 넘을 수 있다) 한도는 `none`이 아니라 `unsupported`(`cip_digraph_limit`)다. 중심에서 256번째 구간(`MAX_SPHERES`)을 넘어 펼쳐야 하는 비교도 같은 사유다(묶인 가지의 비교가 구간마다 한 단계씩 재귀해 2 MiB 스택을 넘지 않게 하는 상한이다). 한도에 걸린 비교는 `item_nodes + 1`로, 그 밖의 비교는 거절되었더라도 실제로 만든 노드 수로 센다(거절은 비교를 멈추지 않고 그 원자를 자식 없는 잎으로 보고 비교를 끝내므로 사유와 노드 수가 원자 식별자 순서에 달리지 않는다). 규칙 2에서 표시 없는 원자는 표의 질량수(가장 흔한 동위원소)로 읽되, 표시 없는 원자를 그 표 질량수와 같은 표시와 견주는 비교(`[12CH3]` 대 `CH3`)는 동률도 순서도 아니고 `cip_mass_number`로 거절한다(표시 없는 원자를 가장 흔한 동위원소로 읽으면 동률이고 원자량으로 읽으면 표시 쪽이 아래이므로 결과가 읽는 방법에 달려 있다. RDKit 2022.03.2는 `[12CH3]`를 아래로 둔다). 표보다 작거나 큰 표시(`[11CH3]`, `[13CH3]`)는 어느 쪽으로 읽어도 같으므로 순위를 낸다. 규칙 3은 P26a-1에는 없어서 이중결합이 갈라놓을 수 있는 동률을 임시 사유 `cip_rule_3_pending`으로 거절했고(P26a-2가 규칙 3을 더하며 이 사유를 없앴다), 규칙 4·5가 깰 수 있는 동률(고리 cis/trans, 데칼린 다리목, 2,3,4-트리히드록시글루타르산)은 `cip_rule_4_or_5_needed`로 거절한다. 공개 연산·HTTP·CLI·웹·CONTRACT는 바뀌지 않았다(연산 수 26 그대로, `chem.cip`은 P26b). 검증: `crates/domain/tests/cip/`(손으로 만든 3D 오라클, 공개 사례, 동위원소, 재번호 불변 속성 시험, 순진한 참조 구현과의 교차 검증), `crates/domain/tests/cip-fixtures.json`, RDKit 2022.03.2 `rdCIPLabeler` 수동 비교 `scripts/verify-cip-rdkit.py`(수동 실행이며 `npm run check`와 CI 밖, 동등성은 주장하지 않음). P26a-1 당시 미구현: 이중결합 E/Z, 규칙 3·4·5, 의사비대칭 r/s, 헤테로방향족, 후보 탐색(`scope`), `chem.cip` 연산과 웹(이 중 E/Z, 규칙 3, 후보 탐색은 아래 P26a-2가 했다).
- P26a-2(도메인 내부 전용, 진행 중이며 P26 완료가 아니다): 규칙 3(Z가 E보다 위)과 이중결합의 E/Z 레이블을 `crates/domain/src/cip.rs`와 새 `cip/bond.rs`에 더했다. 공개 연산·HTTP·CLI·웹·CONTRACT는 바뀌지 않았다(연산 수 26 그대로). 새 공개 함수는 `label_double_bonds(graph, bonds, Limits, &dyn Interrupt) -> Result<Vec<BondReport>, Stop>`(`label_centers`와 같은 한도·중단·결정적 작업 세기·`MAX_SPHERES`)와 `candidates(graph, Limits, &dyn Interrupt)`(입체성이 있을 수 있는 중심과 고리가 아닌 이중결합; 고리 이중결합은 후보가 아니고 `none`은 목록에 없다)다. 리간드 이중결합의 기술자는 결합마다 고유하다: 각 끝의 두 치환기를 중심 레이블과 같은 순위 기계로 매기고(반대쪽 끝은 리간드가 아님) 저장된 관계를 E/Z로 읽는다(저장된 기준이 그 끝의 더 높은 위치가 아니면 끝마다 관계를 한 번 뒤집고, `same_side`가 Z). 끝의 위치는 명시된 이웃, 원자가 모델이 주는 수소, 두 위치를 채우기 위한 고립 전자쌍(N·O·S·P·Se만, 가장 낮은 위치)이다. 상태: `assigned`(E/Z), `none`(한 끝의 두 치환기가 규칙 1a–3으로 구별되지 않음; 기록이 있으면 경고 `StoredNotStereogenic`), `unspecified`(기록 없음), `unknown`(저장된 `unknown`), `ambiguous`, `unsupported`(누적 이중결합 `cip_double_bond_structure` 등). 규칙 3이 필요한 비교에서 리간드 이중결합에 기록이 없거나 `unknown`이면 결과는 `ambiguous`(`cip_ligand_stereo_unspecified`)이고 추측하거나 `none`으로 하지 않는다. RDKit 2022.03.2는 기록 없는 결합을 E 아래에 두고 레이블을 내므로(예: `F[C@H](/C=C\C)C=CC`는 RDKit이 S) 이 모델과 다르며, 그 순서가 문서화된 IUPAC 읽기라는 근거를 찾지 못해 따르지 않았다(P26a-3 이후에도 그대로이며 사용자 결정 사항으로 남아 있다). 규칙 3 비교에서 두 다이어그래프의 같은 위치에 있고 부모와 같은 이중결합으로 이어진 두 노드는 그 기술자가 무엇이든 같으므로 기술자를 묻지 않는다(1,4-디에틸리덴사이클로헥세인·1,3-디에틸리덴사이클로뷰테인·1,5-디에틸리덴사이클로옥테인은 두 가지가 같은 결합에 닿아 둘 다 `none`이고 RDKit과 같다). 서로 다른 결합이 서로의 기술자를 필요로 하면 `cip_stereo_cycle`이다(예: 테트라에틸리덴사이클로뷰테인, 1,3,5-트리에틸리덴사이클로헥세인은 RDKit이 `none`이라 하지만 이 모델은 거절한다). 기술자가 `MAX_RULE_3_NESTING`(4)개를 넘게 중첩되면 `cip_digraph_limit`이다. 한 끝의 두 치환기가 동률이면 다른 끝이 `ambiguous`이거나 거절이어도 결과는 `none`이다(동률은 입체성이 없다는 뜻; 다른 끝이 한도에 걸렸으면 그 비용 때문에 `cip_digraph_limit`이 먼저다). 한 요청 안에서 기술자는 한 번만 계산하고(중첩 한도에 걸린 결과와 순환 거절을 만난 결과는 요청 전체에서는 저장하지 않는다; 순환을 만난 결과는 같은 스택에서만 다시 쓰고, 나중에 묻는 결합은 새로 계산한다) 작업은 묻는 쪽마다 자기가 필요로 한 것의 닫힘으로 세므로 요청 순서와 번호 매김이 개수를 바꾸지 않는다(결합 목록을 모든 순서로 물어도 레이블·사유·비용이 같음을 시험하고, 생성한 고리 분자 26,273개(이중결합 2–5개)에서 이전에는 50개가 순서에 따라 달랐다). 임시 사유 `cip_rule_3_pending`은 없앴고 규칙 4·5 거절(`cip_rule_4_or_5_needed`)은 유지한다: 갈라야 할 동률에 입체성이 있을 수 있는 이중결합이 있으면 규칙 3으로 가르거나 `ambiguous`이고 틀린 `none`은 없다. 누적 이중결합(알렌)은 규칙 3에서는 비입체로 읽고 그 자체는 `unsupported`이며 축은 동률일 때 규칙 4·5로 거절한다. 기본 한도 측정(이슈 #113 후속 3, 같은 두 리간드의 동률이 최악): 아다만틸 6,696, 큐빌 119,646(항목 한도 20,000을 넘어 기본값에서 `cip_digraph_limit`; P26a-3에서 이 수가 바뀌었다), 나머지 융합 다고리 리간드 494–5,100노드이며 기본값은 바꾸지 않았다. 검증: `crates/domain/tests/cip/rule3.rs`와 확장된 순진한 참조 구현(변 배정으로 E/Z를 따로 계산)과 교차 검증, 쌍둥이 분자 생성, 사례 84개(`cip-fixtures.json`; 고리에 붙은 이중결합 분자 13개는 RDKit과 대조하려고 만들었다), RDKit 수동 비교 `scripts/verify-cip-rdkit.py`(E/Z와 R/S의 원자 순서 뒤집기 검사 포함; 84 fixtures, 비교한 원자 40개·결합 55개, 비교하지 않고 보고만 하는 informational 15행, 0 problems), 변이 시험(규칙 3 순서·뒤집기 규칙·순환 스택·후보 탐색 변이는 시험이 잡았고, 잡히지 않은 변이는 동등하거나 방어용 중복이었다). 고리 이중결합은 후보 탐색에서만 빠지고 저장된 고리 이중결합은 고리 크기를 따지지 않고 `label_double_bonds`가 E/Z를 낸다. 방향족 결합은 `cip_aromatic_system`으로 거절한다. 후보 목록은 E/Z 단위의 전체 목록이 아니다(고리 이중결합은 나오지 않는다). 중단은 후보 탐색이 건너뛰는 원자·결합마다 묻는다. 스택: 가장 깊게 만들 수 있는 경우(서로 기다리는 기술자 4개, 각 구 25–32개 깊이, 그 위에 동률 줄기 215단계)를 디버그 빌드에서 스택을 줄여 가며 쟀더니 약 0.89 MiB였고 줄기 250단계만으로 약 0.92 MiB, 기술자 중첩만으로 약 0.13 MiB라서 한도를 바꾸지 않았다(시험은 1.5 MiB로 돈다). 문서화된 한계: 이중결합의 끝은 `MAX_NESTED_SPHERES`(32)구, 중심의 리간드는 `MAX_SPHERES`(256)구 안에서 순위를 매기므로 33–256구 떨어진 곳에서만 갈리는 두 치환기는 중심에서는 가려지고 이중결합 끝에서는 `cip_digraph_limit`으로 거절된다(틀린 레이블은 없다). 1,3,5-트리스(알킬리덴)사이클로헥세인에서 프로필리덴 결합의 레이블이 RDKit과 반대였던 문제(이슈 #120)는 P26a-3에서 거절로 정리했다(아래). 미구현: 규칙 4·5, 의사비대칭 r/s, 헤테로방향족, `chem.cip` 연산(P26b)과 웹, 고리 크기에 따른 이중결합 판단, 서로 다른 결합이 서로의 기술자를 필요로 하는 대칭(1,3,5-트리에틸리덴사이클로헥세인 등)에서 대칭을 보고 `none`을 내는 일.
- P26a-3(도메인 내부 전용, 진행 중이며 P26 완료가 아니다; 공개 연산·HTTP·CLI·웹·CONTRACT는 바뀌지 않았다, 연산 수 26 그대로): 이슈 #120(리간드 이중결합의 기술자를 RDKit과 다르게 읽는 경우)을 거절로 정리했고 두 효율 항목을 처리했다. 원인(RDKit 2022.03.2 `rdCIPLabeler`와 변종 분자의 대조로 확인): 이 모델은 규칙 3이 필요로 하는 리간드 이중결합의 기술자를 전체 분자에서 순위를 매겨 읽고(각 끝의 두 치환기), RDKit은 레이블을 붙이는 단위(중심 또는 이중결합의 한 끝)를 루트로 하는 다이어그래프 안에서 읽는다. 둘이 달라지는 경우는 두 가지다. (1) 잘림: 이중결합 `X=Y`의 다이어그래프는 `X`가 루트이고 실제 자식 `Y`가 없어서(중복 노드만 있다), 리간드 이중결합의 끝 순위가 `X`의 이웃을 보면 전체 분자에서는 `Y`가 있고 다이어그래프에서는 없다. 사슬만 있는 분자(비고리)에서도 일어난다(예: `C/C=C(/C/C(CC(C)C)=C/C)\C/C(CC(C)C)=C\C`, RDKit E이고 전체 분자 읽기는 Z; 이소뷰틸 대신 에틸이면 둘이 같고 RDKit과도 같다). (2) 고리 닫힘: 고리는 다이어그래프에서는 단위가 들어간 원자에서, 전체 분자에서는 다른 곳에서 닫히므로 고리를 도는 순위는 이웃의 순서가 달라질 수 있다(이슈의 `C1/C(=C/CC)C/C(=C/C)C/C(=C/C)1`은 두 효과에 모두 걸린다: 변이 시험에서 한 효과만 꺼도 이 결합은 여전히 거절된다). 어느 읽기가 IUPAC의 뜻인지 공개 문서로 정하지 못해 맞는 쪽을 고르지 않고, 두 읽기가 다를 수 있는 곳을 `unsupported`와 새 사유 `cip_rule3_nested_descriptor`(`Reason::Rule3NestedDescriptor`; 사유 어휘 시험에 더했고, 사유끼리의 우선순위는 `cip_stereo_cycle` 다음 `cip_ligand_stereo_unspecified` 앞이다)로 거절한다. 조건(번호 매김·결합 순서와 무관하다): 단위의 규칙 3 비교가 읽은 리간드 이중결합마다 그 끝 순위가 (a) 고리 닫힘 중복 노드를 만났거나(그 순위가 읽은 다음 기술자도 같다), (b) 단위가 이중결합이면 그 결합의 원자를 펼쳤고 결합을 다이어그래프에서 뺀 순위가 다르게 읽히면 거절한다. 한 끝의 두 치환기가 동률인데 그 동률이 고리 닫힘도 단위의 원자도 보지 않았다면 어느 읽기에서도 입체가 아니므로 거절하지 않는다(테트라메틸렌사이클로뷰테인 등). 그 동률이 기술자를 하나도 읽지 않았다면(`=CH2`의 수소 둘) 다른 끝이 무엇을 읽었든 거절하지 않고(예: `C=C(/C/C(CC(C)C)=C/C)\C/C(CC(C)C)=C/C`의 `=CH2` 결합은 `none`이고 RDKit과 같다; 검토 전에는 다른 끝의 두 팔이 읽는 기술자가 결합의 원자 때문에 다르게 읽힌다며 거절했다), 읽었다면 읽은 기술자를 같은 방식으로 검사한다. 두 끝이 모두 동률이고 서로 다른 기술자를 읽었으면 둘을 합쳐 검사한다(둘 중 하나만으로 충분했을 결합을 거절할 수는 있어도 틀린 레이블을 내지는 않는다; 어느 쪽이 '작은지'는 결합 식별자를 따라 번호 매김에 의존하게 되므로 고르지 않는다). 검사는 단위의 결과에만 하고 요청 안에 저장된 기술자는 건드리지 않는다. 무작위 분자 대조(RDKit 2022.03.2, 이중결합 246,734개와 중심 24,899개; 고리 분자·비고리 분자·리간드가 이중결합을 가진 분자·중심이 있는 분자 등 15개 생성 집합; 생성기와 대조 스크립트는 저장소에 없다): 변경 전에는 이중결합 1,909개(아래 방향 충돌 5개 포함)와 중심 5개의 레이블이 RDKit과 달랐고, 변경 후에는 이중결합 4,811개(약 1.9%)와 중심 661개(약 2.7%)가 새 사유로 거절되며 이를 뺀 레이블은 모두 RDKit과 같다(남은 5개는 RDKit이 "Conflicting single bond directions"로 입체를 버린 생성 SMILES의 방향 표기 충돌이며 변경 전에도 같았다). 검토 1차에서 같은 15개 집합을 코드 변경 후 다시 돌렸더니 271,633개 항목 가운데 레이블·사유·작업량이 달라진 것이 없었고 순서 불일치도 없었다(`=CH2` 끝이 없는 집합이라 동률 예외 변경이 닿지 않는다). 같은 검토에서 RDKit이 입체표지를 만들어 주는 새 무작위 집합 4개(고리 0–3개, 고리 이중결합 최대 1개와 고리 밖 이중결합, 융합·다리 고리, F·Cl 치환기, 중심; 이중결합 78,991개 가운데 34,959개와 중심 22,682개 가운데 13,500개를 비교, 방향 충돌 분자 1개는 제외)를 더 돌렸다: 이중결합의 레이블은 모두 RDKit과 같았고(8개의 8원 미만 고리 이중결합은 RDKit이 `none`을 주는 문서화된 차이라 뺐다), 중심 5개가 달랐다. 이 5개는 코드 변경 전에도 같고 이번 변경과 무관하며, 4원 고리 둘이 융합한 작은 다고리(예: `C12=CC[C@@]1(C)C(C=C)=C2`의 원자 3은 이 모델 R, RDKit S)이고 원인은 가리지 못했다(규칙 1b의 중복 노드 순서로 보이나 확인하지 않았다). 미해결 항목에 적었다. 거절된 것 중 RDKit과 같은 답이었을 것은 이중결합 2,906개와 중심 656개다(거절이 넓은 편이다. 더 좁히려면 위의 두 읽기가 실제로 다른 경우를 가려내야 하는데 그것은 이 모델이 어느 읽기를 따를지 정한 뒤에 가능하다). 시험: `crates/domain/tests/cip-fixtures.json`의 `rdkit_differs` 사례를 거절 사례로 바꾸고(프로필리덴 결합은 거절, 두 에틸리덴 결합은 E·Z로 RDKit과 같음) 비고리 이소뷰틸·에틸·동일 기술자, 고리 리간드, 고리 중심, 테트라메틸렌사이클로뷰테인 등 9개를 더했고 검토 1차에서 `=CH2` 사례 1개를 더했다(94 fixtures, `scripts/verify-cip-rdkit.py`가 비교한 원자 43개·결합 79개, informational 21행, 0 problems). 순진한 참조 구현 시험은 새 사유를 허용하되 거절이 중심의 5%를 넘으면 실패한다. 변이 시험(고리 닫힘 규칙·잘림 효과·동률 예외·끝 접촉·중심 검사·결합 검사·비교 무시, 한 번만 세기, 모든 위치쌍 비교; `--cache` 없이 실행)은 모두 시험이 잡았다. 효율 (a, 임시 계수기로 측정했고 저장소에는 없다; 다른 변경이 섞인 값이다): `Engine::nodes()`가 호출될 때마다 규칙 3 닫힘 비용을 다시 계산하고 기록을 복제하던 것을, 닫힘 계산은 복제하지 않고 빌려 읽도록 바꾸고 한 쌍의 비교가 끝난 뒤 한 번만 부르게 했다. 처음 판은 (아레나 크기, 요청한 기술자 수)로 값을 저장했는데, 호출이 연달아 두 번뿐이라 저장한 값이 낡을 수 없음을 검토 1차에서 확인했고(적중 3,661,625번 가운데 새로 계산한 값과 다른 것 0) 저장을 없앴다. 닫힘 계산 횟수는 저장 판과 같다(측정: 프로펜일 이중결합 8개인 쌍둥이 가지 분자에서 `nodes()` 호출·닫힘 계산이 56회에서 22회로, 닫힘 방문 수는 56→40; 프로펜일 두 개를 단 4차 탄소 사슬(깊이 3과 6)로 된 같은 두 리간드의 닫힘 계산은 저장 판에서 74→26, 116→38이었고 이번에 다시 재지 않았다. 시간은 5회 반복에 4.5ms 대 4.8ms, 3.7ms 대 3.8ms, 7.5ms 대 7.4ms로 차이를 측정하지 못했다). 효율 (b): `could_differ`가 내부 중심 검사마다 같은 기술자의 닫힘 비용을 다시 세던 것을, 한 동률 분류 안에서는 기술자마다 한 번만 세도록 바꿨다(`cip-fixtures.json` 마지막 사례의 중심 1은 질문마다 다시 세면 624노드라 한도 600에서 `cip_digraph_limit`이지만 한 번만 세면 592노드라 `none`이다; 시험 `a_descriptor_needed_by_several_questions_is_charged_once_per_classification`이 질문마다 다시 세는 변이를 잡는다. 변경 전 코드는 같은 분자에 번호에 따라 510–596을 셌다). 이 작업에서 드러난 기존 결함도 고쳤다: 내부 중심 후보의 같음 분류가 이웃이 나열된 순서(곧 식별자)에 따라 어느 쌍을 비교하는지가 달라 같은 분자의 작업량이 번호 매김에 따라 달랐다(쌍둥이 가지 분자에서 위 수가 510–596). 이제 한 원자의 위치쌍을 모두 비교하므로 번호 매김과 무관하게 같다. 대가로 일부 작업량이 조금 늘었다(아다만틸 6,488→6,696, 바이사이클로[2.2.2]옥틸 1,438→1,446, 큐빌 119,162→119,646; `rule3.rs`의 측정표를 고쳤다). 미해결(사용자 결정 필요): (1) 어느 읽기(전체 분자 또는 다이어그래프)를 정답으로 삼을지 — 정하면 거절을 좁히거나 없앨 수 있다. 권고: 거절을 유지하고 P26b에서 이 사유를 그대로 노출하며, 공개 IUPAC 문서나 사용자가 허용한 기준이 생기면 그때 정한다. (2) 규칙 4·5, 의사비대칭 r/s, 헤테로방향족, 위 거절 비율을 줄이는 일은 후속이다. (3) 검토 1차에서 찾은 기존 결함 두 가지, (가) 요청 순서에 따라 중첩 한도를 우회하는 일(이슈 #122)과 (나) 4원 고리 둘이 융합한 작은 다고리에서 중심의 R/S가 RDKit과 다른 일(이슈 #123)은 P26a-4에서 처리했다(바로 아래).
- P26a-4(도메인 내부 전용, 진행 중이며 P26 완료가 아니다; 공개 연산·HTTP·CLI·웹·CONTRACT는 바뀌지 않았다, 연산 수 26 그대로): P26a-3이 남긴 기존 결함 두 가지를 정리했다. 항목 A(이슈 #122): `Oracle::analysis`가 기억해 둔 기술자를 중첩 한도(`MAX_RULE_3_NESTING`)보다 먼저 꺼내 써서, 요청 안에서 가장 깊은 기술자를 먼저 물으면 윗 기술자가 한도를 우회해 E/Z를 냈다(`nest(0, 4, 1)`의 이중결합 62개 가운데 결합 4와 173이 역순 요청에서 Z·E, 정순·단독 요청에서 `cip_digraph_limit`; `nest(0, 4, 2)`는 결합 4와 233). 이제 저장하는 분석마다 계산이 몇 단계 깊이까지 갔는지(`Analysis::height`, 자기 자신 포함)를 같이 저장하고, 저장본은 묻는 위치에서 `위치 + 높이 <= MAX_RULE_3_NESTING`일 때만 쓰며 넘으면 처음 묻는 것처럼 다시 계산한다(그 결과는 한도에 걸린 것이라 저장하지 않는다). 순환을 만난 분석의 높이는 스택에 달려 있어 같은 스택에서만 쓰는 기존 규칙을 그대로 두었다. 작업량 세기도 같은 위치 규칙을 따른다: 항목에서 한 단계씩 내려가며(`closure`는 깊이 우선이 아니라 층별) 저장본이 있어도 그 위치에서 한도를 넘는 기술자는 없는 것으로 세어(`cap + 1`), 아무것도 저장하지 않은 요청이 센 값과 같다. 시험 `the_nesting_bound_gives_every_bond_the_same_answer_in_any_request_order`는 `nest(0, 4, 1)`·`nest(0, 4, 2)`의 모든 이중결합에서 단독 요청의 (상태, 노드 수)를 기준으로 정순·역순·무작위 순서 6개·무작위 부분집합 6개의 요청이 결합마다 같은 답을 내는지 본다(변경 전에는 결합 173이 `("E", 1786)`이고 단독은 `("unsupported:cip_digraph_limit", 40004)`로 실패). 변이 시험 6개(저장본에 높이 무시, 작업량 세기에서 한도 무시, 저장본이 쓰인 높이를 세지 않음, 한도 경계 하나 어긋남, 아래 단계 시작 깊이, 높이에서 자기 자신 빼기; `--cache` 없이 실행)는 모두 이 시험이 잡았다. 기존 15개 집합과 새 집합의 순서 불일치 검사(결합 5개 이하인 분자를 모든 회전·역순으로 묻는다)는 0건이었다. 항목 B(이슈 #123): 원인은 규칙 1b다. 규칙 1b는 복제 노드를 '대응하는 비복제 원자'까지의 거리로 비교하는데, 이중결합이 먼 쪽 원자에 더하는 부모의 복제 노드는 이 모델이 부모까지(복제 노드보다 한 구 가까운 곳)로 재고, RDKit 2022.03.2는 이중결합의 복제 노드를 모두 자기 구에서 재고 고리를 닫는 다중결합이 더하는 둘째 복제 노드는 그보다 아래에 둔다. 규칙 1a·2가 같은 두 리간드를 규칙 1b가 가르는 경우가 드물고(생성한 고리 분자 집합 4개의 중심 13,500개 가운데 31개) 그 31개 가운데 5개에서 두 읽기의 순서가 달라 레이블이 반대였다. 원인은 실험으로 가렸다: 파이썬으로 계층 digraph와 규칙 1a·1b를 따로 구현해 이 모델의 순서를 그대로 재현함을 확인하고(임시 도구, 저장소에 없다) 복제 거리 읽기를 바꿔 가며 RDKit의 레이블과 맞춰 보았다. 읽기 (가) 이 모델(부모 복제는 부모까지의 거리): 31개 중 26개, 이후 만든 고리 분자 집합 4개(규칙 1b가 가른 260개, 그 가운데 읽기 (가)가 틀린 것 22개)에서도 같은 부분만 틀렸다. 읽기 (나) 이중결합의 복제는 자기 구, 고리 닫힘 복제는 닫는 원자의 구, 고리를 닫는 다중결합의 둘째 복제는 거리 없음(맨 아래): 이 291개(31+41+219) 모두 RDKit과 같았다. 어느 쪽이 IUPAC의 뜻인지는 공개 문서로 정하지 못했다. 규칙의 문장은 '대응하는 비복제 원자까지'이고 이중결합 복제의 대응 원자는 부모(더 가까움)로 읽을 수 있지만 RDKit은 다르게 읽는다. 그래서 어느 쪽도 고르지 않고, 규칙 1b가 두 복제 노드를 비교할 때 두 읽기가 순서를 다르게 매기는 쌍을 만나면 새 사유 `cip_rule_1b_duplicate_distance`(`Reason::Rule1bDuplicateDistance`, `cip_mancude_rule_1b` 바로 다음 우선순위)로 거절한다. 형제인 두 복제 노드의 비교는 거절하지 않는다(복제 노드는 자식이 없어 순서가 아무것도 바꾸지 않고, 아니면 알렌의 `F[C@H](C=C=C)C=C=C`가 `none`에서 거절로 바뀐다; 변이 시험이 잡는다). 거절은 비교한 쌍 단위여서 최종 순서는 같을 수 있는 중심도 거절한다(거절된 중심의 약 3/4은 거절하지 않았다면 RDKit과 같은 답이었다: 변경 전 코드가 RDKit과 같았던 것이 166개 가운데 127개). 틀린 레이블은 내지 않는다. 구현은 `digraph.rs`의 `Origin`(복제가 고리 닫힘인지, 다중결합인지, 고리를 닫는 다중결합의 둘째인지)과 `rank.rs`의 `Distances`·`compare_views`다. 무작위 분자 대조(RDKit 2022.03.2; 생성기와 대조 스크립트는 저장소에 없다): 기존 15개 집합과 설계 때의 4개 집합(합쳐 이중결합 325,701개, 중심 47,579개 가운데 각각 250,403개, 36,616개를 비교)에서 레이블이 다른 것이 0개(방향 충돌 분자 6개는 제외, 변경 전에는 중심 5개가 달랐다)이고 새 사유 거절은 중심 18개(0.04%, 모두 새 4개 집합), 이중결합 0개다. 작은 고리 위주의 새 생성기(`C` 6–11개, 고리 1–3개와 이중결합 2–6개, 4원 이하 고리 포함)로 설계 중에 만든 집합 13개(중심 607,077개 가운데 373,464개 비교)도 불일치 0, 거절 652개(0.11%)였고, 시드를 달리한 마지막 확인 집합 3개(SMILES 120,000개: 작은 고리 2개와 일반 고리 1개; 이중결합 307,283개와 중심 167,221개 가운데 74,238개와 101,638개를 비교)도 불일치 0, 거절은 중심 205개(0.12%)와 이중결합 15개(0.005%; 모두 4원 고리의 고리 이중결합이며 RDKit은 8원 미만 고리의 이중결합에 `none`을 주는 문서화된 차이가 있다)였다. 이 중 불일치 0이라는 말은 이 생성기들에 한한다. 같은 분자 중 하나인 `C1=C[C@]2(C3=C2[C@H]3Cl)C1=C`의 중심은 변경과 무관하게 `cip_ranking_inconsistent`로 거절된다(기존 거절 사유이고 틀린 레이블은 아니다; 생성 집합에서 4개). 시험: `cip-fixtures.json`에 11개를 더했다(94→105 fixtures: 거절 중심 7개(원인을 찾은 5개 + 이슈의 예 + 고리를 닫는 이중결합 예), RDKit과 같은 R/S 3개, 거절 결합 1개; `scripts/verify-cip-rdkit.py`가 비교한 원자 46개·결합 79개, informational 29행, 0 problems; 검토 1차에서 말단 알렌 하나를 더해 106 fixtures, 원자 47개), `rank.rs`·`digraph.rs`의 복제 거리 단위 시험, 사유 어휘 시험(6개), 순진한 참조 구현 시험(새 사유 거절이 중심의 5%를 넘으면 실패). 변경 전 코드는 첫 거절 fixture에서 `"R"`이 나와 실패한다. 변이 시험 10개(거절 끄기, 이중결합 복제의 거리, 고리를 닫는 복제의 거리, 형제 면제, 복제 종류 표시, 읽기의 방향, 고리 닫힘 복제의 거리; `--cache` 없이 실행) 가운데 9개를 시험이 잡았고 하나(형제 면제를 '둘 다 복제'에서 '하나라도 복제'로)는 복제와 일반 원자의 비교는 규칙 1b에서 동률이어서 같은 동작이라 동등 변이다. 한 단위의 작업량 세기는 거절된 쌍의 동률 분류를 건너뛰어 줄어들 수 있다(기존 집합 373,310개 가운데 1개: 0.00027%). 검토 1차(이 PR, 8건; 생성기와 임시 도구는 저장소에 없다): (G1·G2) 거절이 쌍 단위여서 최종 순서가 달라지는데 거절하지 않는 중심이 있을 수 있다는 지적을 두 읽기를 끝까지 돌리는 임시 오라클(내부 스위치로 규칙 1b의 읽기를 문자 그대로 또는 구 기준으로 고정하고 거절을 끄고, 형제 면제를 끈 판도 만들어 항목마다 최종 우선순위·E/Z를 비교; 변경에는 들어가지 않았다)로 확인했다. 거절하지 않았는데 두 읽기의 최종 결과가 다른 항목이 0개다: 기존 15개+4개+3개 집합(이중결합 633,012개와 중심 214,802개 가운데 거절되지 않은 451,722개와 138,424개)과, 규칙 1b가 닿도록 만든 고리 밀집 집합 3개(`genr1.py` 시드 5001, 일반·알렌형·삼중결합 각 40,000 SMILES; 이중결합 231,646개와 중심 268,169개 가운데 135,755개와 186,552개)에서다. 근거는 코드에도 있다: 한 비교는 두 읽기에서 같은 순서로 쌍을 평가하고 첫 차이 쌍에서 거절하므로, 거절이 없으면 두 읽기의 평가가 모두 같다. 예외는 형제 면제뿐이고, 면제를 끄면 기존 집합에서 중심 7개와 이중결합 12개, 새 집합에서 중심 187개가 거절로 바뀌지만 그 206개 모두 두 읽기의 결과가 같았다(면제는 가려진 차이가 없다). 형제 복제 노드 묶음(구마다 최대 3개)을 모두 세어 보는 단위 시험 `two_readings_of_rule_1b_agree_on_every_pair_of_sibling_groups_that_no_pair_refuses`를 더했다. 거절된 항목 가운데 두 읽기의 최종 결과가 같은 것은 기존 집합에서 중심 184/223개와 이중결합 15/15개, 새 집합에서 249개 중 239개와 326/326개다. 코드 변경 전후로 기존 22개 집합의 레이블·사유·작업량이 같고(거절 비율도 같다), 세 새 집합을 포함해 RDKit 2022.03.2와 대조한 결과 불일치 0개다(기존 22개 집합에서 이중결합 324,641개와 중심 138,254개, 새 집합 3개에서 이중결합 23,974개와 중심 186,435개를 비교; 새 집합의 규칙 1b 거절은 중심 249개와 이중결합 326개). (G3) 기술자의 비용을 여러 번에 나눠 세면(`Counted`) 같은 기술자가 앞 호출에서 한도에 맞지 않는 깊이에서 먼저 만나지고 뒤 호출에서 맞는 깊이에서 만나질 때 순서에 따라 비용이 달랐다. 사이클을 만난(저장되지 않은) 분석이 한도를 넘는 깊이의 기술자를 필요로 하는 합성 상태에서만 재현되고(`what_is_charged_for_descriptors_does_not_depend_on_how_the_asking_is_split`, 변경 전 코드에서 104 대 13으로 실패) 22개 집합과 새 집합에서 순서 의존이 일어난 적은 없다. 고쳤다: 세는 쪽이 지금까지 물은 것 전체의 비용을 한 번에 센다(한 호출의 계산은 그대로이고 호출을 나누는 방식과 순서가 비용에 영향을 주지 않는다). (G4) 한도에 맞지 않는 저장본은 다시 계산하고 그 결과를 저장하지 않지만 `nest(0, 4, 1..5)`(이중결합 62개)에서 역순 요청의 되풀이는 8번이고 분석 수는 정순과 같은 68개, 걸린 시간은 9–20ms라 손대지 않았다. (G5) 임시 저장(`provisional`)은 쌓인 결합 목록 전체를 열쇠로 하므로 저장 때와 같은 위치에서만 쓰이고 높이가 그때 한도 안이었으므로 한도를 넘을 수 없다(`debug_assert!`로 적었다). (G6) 고리를 닫는 다중결합은 늘 닫힘 하나와 나머지 만큼의 닫는 복제 노드를 내고 그 구성은 이웃 나열 순서(원자 번호)와 무관하며(시험 `a_ring_closing_multiple_bond_gives_one_ring_closure_and_the_rest_closing_duplicates`), 삼중결합 고리 닫힘은 RDKit과 대조했다(고리 안에 삼중결합이 있는 분자 3,523개, 비교한 중심 3,566개, 불일치 0개). (G7) 규칙 1b의 거리를 `u16::MAX` 표지 대신 `Distance`(`Sphere(u16)` 또는 `Unmeasured`, 산술 없음)로 바꿨고 모든 fixture와 22개 집합의 결과는 같다. (G8) 모듈 문서에서 생성 집합의 통계와 RDKit 버전을 빼고 동작만 남겼으며 문서가 든 SMILES(`C12=CC[C@@]1(C)C(C=C)=C2`, `F[C@H](C=C=C)C=C=C`)는 fixture와 시험(`cip-fixtures.json`, `rule3.rs`)에 있다. 미해결(사용자 결정 필요): (1) 규칙 1b의 거리를 어느 쪽으로 읽을지. 권고: 거절을 유지하고 P26b에서 이 사유를 그대로 노출한다. RDKit의 읽기(나)를 따르면 거절 없이 이 집합 전부에서 RDKit과 같지만 규칙 문장의 가장 자연스러운 읽기와 다르다. 공개 IUPAC 문서나 사용자가 허용한 기준이 생기면 그때 정한다. (2) 거절을 더 좁히려면 쌍 단위가 아니라 단위의 최종 결과가 두 읽기에서 같은지로 판단해야 하며(약 3/4을 되살릴 수 있다) 두 번째 오라클과 엔진을 돌리는 작업이 든다. 규칙 4·5, 의사비대칭 r/s, 헤테로방향족, `chem.cip` 연산과 웹은 후속이다.
- P26b(공개 연산, 진행 중이며 P26 완료가 아니다; P26c 웹 표시는 다음 항목이고 P26d는 남아 있다): 읽기 전용 연산 `chem.cip { document_id, scope?, atoms?, bonds?, time_limit_ms? }`(연산 계약 1, HTTP·CLI 공통, 연산 수 27개, `model_id` `chemifree-cip-1`, `crates/application/src/cip.rs`의 `CipLabeler` 포트와 기본 `BuiltinCip`, `crates/application/src/operations/cip.rs`)가 저장된 사면체 중심의 R/S와 저장된 이중결합의 E/Z를 현재 그래프에서 그때그때 계산한다. 규칙 1a·1b·2·3만 적용하며 규칙 4a–5·의사비대칭 r/s·헤테로방향족·축/평면은 적용하지 않고, 그것들이 깰 수 있는 동률은 `none`이 아니라 `unsupported`(`cip_rule_4_or_5_needed` 등 닫힌 사유 17개, CONTRACT.md "CIP labels")다. 레이블은 저장되지도 되쓰이지도 않고 그려진 마크나 위치를 읽지 않으며(가져온 `AS`/`BS` 주석이나 `(S)` 텍스트도 읽지 않고, 향상된 입체 그룹은 이 빌드에서 무시한다), 응답은 정확한 snapshot을 담고 문서·revision·이력·선택·dirty 상태를 바꾸지 않는다. 항목 상태는 `assigned`·`none`·`unspecified`·`unknown`·`ambiguous`(규칙 3이 필요한 리간드 이중결합의 기하가 명시되지 않음)·`unsupported`(사유 포함)이고, `ambiguous`/`unsupported` 항목이 있으면 outcome이 `partial`이며 항목마다 `cip_descriptor` 손실 항목이 붙는다(나머지 항목은 그대로 레이블이 붙는다). `scope`는 `stored`(기본)·`stereogenic`(저장 기록 없이 입체성이 발견된 항목을 더함; 스캔도 `CipLabeler::candidates` 포트 메서드이고 답을 검증하며, 스캔이 레이블한 항목은 다시 레이블하지 않고 요청 예산 하나를 스캔과 나머지 레이블이 나눈다)·`named`(응답이 말하는 값을 그대로 보낼 수 있고 `atoms`/`bonds`가 필요)이고 `atoms`/`bonds`로 이름 붙인 항목은 어느 범위에서나 항상 평가해 나열한다(이름만 주면 그 항목만, 응답 `scope`는 `named`). 잘못된 식별자·범위·빈 목록은 `invalid_request`(`parameters.atoms[2]` 같은 경로와 `details.value`). 한도는 항목당 digraph 노드 20,000개와 요청당 2,000,000개(요청 전체가 넘으면 결과 없이 `resource_limit`이며 `path`·`details.parameter`·`details.stage`가 멈춘 단계(scan·centers·bonds)를 가리킨다; 사용한 노드 수는 보고하지 않는다)이고 시간 제한 매개변수 `time_limit_ms`가 있다(기본 5초·최대 8초, 이 변경에서 더함, 별도 절 참고; 호스트의 중단은 `cancelled`로 끝낸다). 공개 설명의 서술자 값과의 대응은 CONTRACT.md 표이며(R=2·S=3·E=2·Z=3·none=1·원자 unspecified=6, 나머지 상태는 공개 값이 없다) 다른 프로그램과의 동등성은 주장하지 않는다. RDKit 2022.03.2와의 대조는 수동·한 버전·증거일 뿐이다(`scripts/verify-cip-rdkit.py` 그대로). 증거: 적합성 사례 14개(`stereo-cip-*`, 보류였던 `stereo-cip-label-from-stored-configuration` 포함, 스위트 19), `application` 시험 `cip_operation`(대체 레이블러 검증, 결정성, 번호 매김 불변성, 한도, 모든 사유), 계약·브라우저 스모크의 `chem.cip` 행("18 of 27 operations run"). 아직 없음: 규칙 4a–5(후속 모델 `chemifree-cip-2`), 의사비대칭 r/s.
- P26c(웹 표시만, 서비스·계약·Rust 변경 없음, 진행 중이며 P26 병합 전이라 상태는 in_progress다): 웹 편집기가 `chem.cip` 레이블을 보인다. Stereo 패널의 스위치 둘, "Atom stereo labels"와 "Bond stereo labels"(공개 ShowAtomStereo·ShowBondStereo에 대응, 기본 꺼짐, 저장하지 않음)가 하나라도 켜져 있고 도면에 그 종류의 저장 배치가 있을 때만 웹이 `chem.cip`을 부른다. 둘 다 꺼져 있으면 요청이 하나도 나가지 않는다(`wantsCip`, `cipAsk`). 항상 `{ document_id, scope: "stored" }`만 보내며 `stereogenic`은 요청하지 않는다: 연산은 요청별 시간 제한(기본 5초)을 받지만, 조밀한 그래프의 스캔은 하한 노드 상한이 아직 없어 느릴 수 있기 때문이다(이슈 #127). 스케줄은 P25b-2와 같다(`CheckScheduler` 재사용, 마지막 변경 300 ms 뒤, 요청 하나만 비행 중, 그동안의 변경은 한 번 더, 드래그 중 보류, 훅 `use-cip-labels.ts`, 뷰 규칙 `editor/cip-labels.ts`의 `cipView`). 응답은 스냅샷이 화면의 도면과 같고(`samePropertySnapshot`) 현재 서비스 프로세스에서 온 것일 때만 쓰며, 스위치를 끄면 레이블이 바로 사라지고, 실패한 재확인은 스냅샷이 아직 같을 때만 이전 레이블을 둔다. 검증기 `lib/cip-contract.ts`의 `readCipReply`는 필요한 필드와 값을 모두 확인하되 모르는 필드는 모든 수준에서 무시하며(계약 1의 "clients ignore unknown fields", `hasOnly`를 쓰지 않는다) 상태·descriptor·사유 짝(assigned만 R/S 또는 E/Z, 사유는 ambiguous·unsupported만이며 ambiguous의 사유는 `cip_ligand_stereo_unspecified` 하나, 닫힌 사유 17개), 우선순위가 그 항목의 네 위치를 1–4로 매긴 것인지, E/Z는 결합에만 R/S는 원자에만, `stored`가 스냅샷의 기록과 같은지, 모델·규칙·범위(`stored`·`stereogenic`·`named`), 진단 닫힌 목록(`cip_stored_not_stereogenic`·`cip_slot_unusual`·`cip_scope`·`cip_not_checked`와 오류의 `cip_labeler_invalid`), 손실 항목(ambiguous·unsupported마다 하나, outcome `partial`)을 확인하고 하나라도 어긋나면 응답 전체를 거절해 레이블을 보이지 않는다. 코드를 모르는 well-formed 진단은 계약 1의 버전 전환 규칙(새 진단 코드 허용)에 따라 남기고 무시하며, 형식이 틀린 것만 거절한다. `stored` 범위 응답은 스냅샷의 모든 저장 배치(와 이름 붙인 항목)를 나열해야 하고 이름 붙인 범위는 이름 붙인 항목만 나열해야 하며(`stereogenic`은 그 이상 허용), 알려진 경고는 서비스가 만드는 순서(중심 오름차순, 그다음 결합)여야 한다. 요청은 범위를 항상 명시해 보낸다. 스케줄링은 `scheduled-inspection.ts`의 `InspectionRunner`(순수 클래스, 일치 검사와 CIP 요청이 공유하고 훅은 `use-scheduled-inspection.ts`)이며 스위치를 끄면 마지막 결과를 지우고 비행 중 요청의 답을 버리고, 언마운트(detach)도 비행 중 요청을 폐기한다. 스위치가 켜졌지만 그 종류의 저장 배치가 없으면 패널이 "No stored atom configurations to label."처럼 말하고 요청하지 않는다. 행의 CIP 칸은 저장 배치가 있는 행에만, 그 종류의 스위치 아래에만 나온다. 오버레이 글자는 원자는 결합들 사이의 가장 넓은 틈에, 결합은 가운데의 위쪽에 둔다(`labelAt`). `readCipFailure`는 오류 응답(`model_id`가 항상 붙음)과 `resource_limit` 세부(stage·parameter·limit·request_limit·items·item_limit과 경로의 일치)를 확인하고, 오류는 "CIP labels unavailable: <서비스 메시지>"와 레이블 없음, "Try CIP labels again" 버튼으로 보인다. 캔버스 오버레이(`cip-label-layer.tsx`, `data-editor-overlay`, 포인터 이벤트 없음, 이름 있는 이미지)는 `assigned` 항목에만 글자를 그린다: 원자는 중심 옆에 `(S)`·`(R)`, 결합은 가운데 옆에 `(E)`·`(Z)`이며 고정 오프셋이다. 결합 글자 형식과 배치, 입체 중심이지만 미지정인 원자에 표시를 두지 않는 것은 공개 명세가 정하지 않은 제품 선택이며 원래 프로그램의 동작이 아니다. `none`·`unspecified`·`unknown`·`ambiguous`·`unsupported`는 오버레이 글자가 없다. 패널의 행마다 CIP 칸이 하나 더 붙는다: "CIP: S", "CIP: none, the ligands are equivalent"(서비스가 경고하면 저장 배치가 영향이 없다는 문장 포함), "CIP: not supported - <손실 항목의 사유 문장>", "CIP: ambiguous - <사유 문장>", "CIP: unknown (stored as either)", 응답에 없는 항목은 "CIP: not examined". 각 칸 뒤에 `chem.stereo`의 일치 값이 같이 나온다(레이블은 저장 배치의 것이지 도면의 것이 아니기 때문이다, ST13). 레이블은 문서에 쓰이지 않고(명령이 레이블을 싣지 않는다) 내보내지지 않으며 마크를 건드리지 않고, 향상된 입체 그룹의 의미를 암시하지 않는다(이 빌드는 그룹을 무시한다). "No CIP label is computed" 문장은 "CIP labels describe the stored configuration, not the drawing."로 바뀌었다. 증거: `test:client`(검증기의 수락 사례(배정된 원자·결합, none과 경고, unknown, unspecified, ambiguous, unsupported, partial과 손실 항목, resource_limit 오류)와 변조 거절 약 80가지, 뷰·오버레이·패널 칸·스케줄러 규칙, 변이 검사: 짝 검사·스냅샷 일치·스위치 문턱·오버레이의 non-assigned 표시를 각각 끄고 실패하는 것을 확인), 브라우저 스모크(`cip_labels_web`: 기본 꺼짐에서 요청 없음, 스위치·오버레이·패널 칸·문서 불변·한도 응답; 증거 검사가 아니다). 스모크의 입체 드래그는 패널이 길어져 캔버스가 화면 밖으로 스크롤될 수 있어 드래그 전에 캔버스를 보이게 한다. 미구현: 규칙 4a–5(P26d), 의사비대칭 r/s, 일치하지 않는 항목에 대한 레이블 자동 보정(없음).
- P27a(도메인·명령·이력·파일 형식 v7만이었고 그 단계에는 공개 연산·HTTP·CLI·웹·CONTRACT의 `Stereo groups` 절·스냅샷 필드가 없었다; 와이어 노출은 아래 P27b, 웹은 P27c): `crates/domain/src/stereo_group.rs`가 향상된 입체 그룹을 문서 내용에 `StereoTable` 옆에 둔다. 그룹은 ID(`e1`, `e2`, ... 재사용 없음, `next_group`)와 종류(`absolute`·`and`·`or`, 저장·와이어 이름은 `absolute`), **진술된 대로 저장한 번호**(`Option<i32>`, int32 전체, 0과 음수도 그대로이며 특별한 뜻이 없다)와 멤버 원자 집합을 가진다. 해석 번호(`interpreted_number`: 번호가 없으면 0, `absolute`는 없음)와 표시 문구(`label`: `or0`·`and2`·`abs`)는 계산만 하고 저장하지 않는다. `partition()`은 종류와 멤버 집합만 비교해 ID·번호·문구와 무관하게 의미를 비교하고(`or1`과 `and1`은 다르다), `canonical_numbers`는 멤버만으로 종류별 1부터 촘촘한 번호를 매겨 P27b 작성기가 쓸 와이어 번호를 정한다(`partition`·`canonical_numbers`·`label`·`interpreted_number`는 P27b·P27c가 읽을 접근자이고 지금은 시험과 검증만 쓴다)(저장 번호를 읽지 않는다). 불변식은 `Content::validate`가 복원·로드·이력 재생마다 검사한다: 멤버는 저장된 사면체 중심(`unknown` 아님), 그룹은 멤버 1개 이상, 원자는 최대 한 그룹, `absolute`는 번호 없음, 문서에 `absolute` 그룹은 최대 하나(공개 명세의 STEABS 모음이 하나라는 데 맞춘 제품 규칙이고 분자 단위인지는 측정되지 않았다), 종류(`and`·`or`)별로 해석 번호가 서로 다르다. 번호 없음과 명시한 0은 저장값이 다르지만 와이어에서는 같은 0이라 한 문서에 함께 둘 수 없다(보수적 선택, 아래 결정 필요). 그룹 수와 멤버 수는 저장된 중심 수로 이미 `MAX_ATOMS` 이하이므로 따로 상한을 두지 않았다. 명령 8개(도메인 `Command`; 와이어 DTO는 아직 없다): `CreateStereoGroup`·`DeleteStereoGroup`·`SetStereoGroupKind`·`SetStereoGroupNumber`·`AddStereoGroupMembers`·`RemoveStereoGroupMembers`·`MergeStereoGroups`·`SplitStereoGroup`(`GroupRef::Created`로 `$N`). 거절 코드는 `stereo_group_*` 11개(`unknown`·`empty`·`member_not_center`·`member_taken`·`member_absent`·`number_not_allowed`·`number_taken`·`abs_exists`·`same`·`kind_mismatch`·`split_abs`)이고 같은 종류에 같은 번호(또는 둘 다 번호 없음)를 만드는 번호·종류 변경은 거절하며 병합을 가리킨다(D3). 이 그룹 명령들은 공개 명세에 없는 chemifree의 제품 표면이다. 멤버가 구성 해제·`unknown`·이웃 변경·원자 삭제로 저장된 사면체 중심이 아니게 되면 트랜잭션 끝 한 곳(`apply_reporting`의 `prune`, 명령마다 돌지 않는다)에서 그룹을 떠나고 빈 그룹은 삭제되며, 이력은 새 `ChangeSet.stereo_groups`(그룹 전체의 전·후)로 되돌리고 그룹 ID는 undo/redo에서 같다. 트랜잭션 `notes`(`Applied.group_notes` → 기존 `Loss` 모양, 영향 `stereo`, 동의 불필요)는 하나의 규칙으로 만든다(`meaning_changes`, 트랜잭션 전·후 표의 원자 단위 비교): 트랜잭션 전 같은 그룹의 멤버 둘 이상 사이의 관계가 끝에서 더는 성립하지 않거나 뜻이 바뀌면 통지다. 그래서 통지는 자동 탈퇴(`stereo_group_member`, 관계가 끊기면 이유에 적는다)와 빈 그룹(`stereo_group`), 남은 멤버가 갈라지거나 그룹 밖이 됨·종류가 바뀜(`stereo_group_relation`, `absolute`로 바뀌면 `dropped`, 아니면 `normalized`), 병합(트랜잭션 전 서로 다른 그룹이던 멤버가 끝에서 한 `and`·`or` 그룹에 있을 때, 원래 그룹의 종류와 무관하다: 모두가 함께 남으면 `normalized`, 아니면 `dropped`이며 이유가 그렇게 말한다. 종류가 달라졌으면 같은 통지가 그 변경도 말하고 별도 `KindChanged`는 내지 않는다; 번호는 해석 번호나 종류가 다를 때만 버려졌다고 적는다. `absolute` 그룹에 모이면 관계를 말하지 않으므로 병합이 아니고, 관계가 있던 그룹의 `absolute`로의 종류 변경만 `dropped`로 보고한다)이다. 번호만 바꾸기·멤버 추가·`absolute` 그룹이거나 멤버가 하나인 그룹의 변화·트랜잭션 안에서 만들고 없앤 그룹은 통지가 아니다. 그룹 삭제(멤버 둘 이상)와 `and`↔`or`는 통지다. 통지는 트랜잭션 끝 상태만 비교하므로 중간 명령의 사연에 달리지 않는다. 한 가지 대가: 중간 명령은 멤버를 진술된 대로 본다(구성을 지운 중심이 마지막 `prune` 전까지 그룹에 남아 있어, 예를 들어 그 그룹이 유일한 `absolute`면 두 번째 `absolute`는 거절된다. 보수적이고 시험으로 고정했다).  AND에 1:1 같은 비율을 말하지 않는다(혼합 의도만). 파일 형식 v7: `stereo_groups`(ID 순, `{kind, number|null, members}`, 멤버는 오름차순으로 쓰고 다른 모든 목록처럼 순서와 무관하게 읽으며 중복 멤버는 거절한다)와 `next_group`, 이력 항목의 `stereo_groups`; v6 모듈을 얼려 v6 파일이 그룹을, v7 파일이 그룹 필드 생략을 갖지 못한다. v6 문서·초안은 빈 그룹으로 읽고 첫 저장 전에 `migrated/<id>.v6.json`(초안은 `.draft.v6.json`)을 보관한다. 명시적 `None` 상태와 번호 출처 필드는 두지 않았다(필요하면 나중에 버전을 올린다). `chem.cip`·`chem.stereo`·`chem.identity`·`chem.substructure`는 그룹을 읽지 않는다(P27b가 `chem.stereo`에 정보 진단 하나만 더한다). 시험: 도메인 `crates/domain/tests/stereo_group.rs` 41개와 `document.rs` 단위 1개, 제공자 `crates/providers/tests/stereo_group_format.rs` 8개(v6 고정 파일 `v6-stereo-document.json`·`v6-stereo-draft.json`), 응용 노트 3개. 변이 시험(`--cache` 없이): 처음 36개 가운데 33개를 잡았고 나머지 3개는 아무것도 바꾸지 않는 변경 하나(`v6-draft-arm`), 모든 그룹을 거절하게 만들어 엉뚱한 이유로 잡힌 변경 하나(`final-validate`), 트랜잭션 끝의 그룹 검증을 끈 변경(`final-validate-off`)이다. 마지막 것은 살아남았다: 명령마다 사전 조건을 검사하므로 이 검증은 앞으로 생길 명령 오류에 대한 이중 방어일 뿐이다. 검토 1차에서 통지 규칙을 새로 쓰고 그 조건 16개를 다시 변이했다: 처음에 1개(서로 다른 종류 병합 걸러내기)와 응용 3개가 살아남아 시험 2개(`members_moved_into_a_group_of_another_kind_are_a_kind_change_not_a_merge`, `absolute`로의 종류 변경 사례)를 더한 뒤 16개 모두 잡혔다. 2차 검토에서 병합 원천을 변경 전 그룹으로 정하도록 바꾸고(종류가 다른 병합, 같은 트랜잭션의 병합 뒤 종류 변경) 그 조건 8개를 다시 변이해 모두 잡았다. 공개 명세로 정해지지 않아 주장하지 않는 것: 그룹 없는 중심의 chiral 플래그, 번호가 붙는 `absolute`, 이중결합 멤버, V2000·CXSMILES의 그룹 표현, CDX의 258 넘는 번호, 분할·병합·재번호 규칙(라벨만 바꾸면 손실이 아니고 멤버를 합치는 충돌은 손실이라는 것 외). 같은 종류·같은 번호를 두 번 진술한 입력을 한 그룹으로 읽는 일과 외부 번호 충돌 처리는 가져오기 쪽(P28·P29)이 맡는다. 결정 필요: (1) 번호 없음과 0의 공존 — 지금은 거절(보수적), 대안은 저장값 기준 유일성(와이어에서 한 그룹으로 합쳐짐) / 권고: 지금 유지. (2) `absolute` 그룹 하나라는 단위(문서/분자) — 지금은 문서 / 권고: 유지. (3) 병합·분할 통지의 `stereo_group_relation` 처분(병합은 모두 함께 남으면 `normalized`, 아니면 `dropped`; 분할·멤버 제거·`absolute`로의 변경은 `dropped`)을 이용자와 확인. `stereo_group_*` 와이어 이유는 P27b에서 왔다.
- P27b(와이어·스냅샷·통지·SMILES 손실·적합성·문서, 진행 중이며 P27 완료가 아니다; 웹 표시·편집은 P27c, 형식 입출력은 P28·P29, 연산 수 27 그대로): P27a의 도메인 명령 8개가 `document.transaction`의 JSON 명령이 되었다(`create_stereo_group`·`delete_stereo_group`·`set_stereo_group_kind`·`set_stereo_group_number`·`add_stereo_group_members`·`remove_stereo_group_members`·`merge_stereo_groups`·`split_stereo_group`; `crates/application/src/contract/command.rs`). 모든 키가 필수이고 번호는 `null`을 포함해 명시해야 하며(`number` 생략은 `invalid_request`), 모르는 키·`abs` 같은 종류 이름·정수가 아닌 번호도 `invalid_request`다. 그룹은 `eN` 또는 `"$N"`(`create_stereo_group`·`split_stereo_group`이 만든 그룹), 원자는 `aN` 또는 `"$N"`이다. 번호는 JSON 정수이고 int32 밖(64비트 안)이면 `invalid_command`와 이유 `stereo_group_number_range`(와이어가 정하는 12번째 이유, 도메인은 이 값을 보지 못한다)이며 64비트를 넘으면 `invalid_request`다. 도메인 거절 11개는 `EditError::StereoGroup` → `ApplicationError.invalid_stereo_group` → `reason`과 `command_index`로 나가고, 해소되지 않는 `$N`과 원자 자리에 온 결합·그룹 ID는 이유 없는 `invalid_command`다(설계의 `stereo_group_member_not_center`는 결합 ID에 쓰지 않았다: 다른 명령의 잘못된 식별자와 같게 두었다). 스냅샷 `stereo.groups`는 항상 있고 ID 순이며 `{id, kind, stored_number, number, label, members}`(멤버 오름차순, `label`은 P27a `label()`이 만든 `abs`·`and2`·`or0`·`or-3`이고 설계 예의 `OR 2`는 쓰지 않았다)이다. 통지는 P27a의 `Applied.group_notes`가 기존 `notes`·`loss_report` 모양으로 나가고(`stereo_group_member`·`stereo_group`·`stereo_group_relation`, `stereo_configuration` 통지 뒤) 통지가 있으면 응답은 `partial`이며 undo/redo는 통지가 없다. SMILES 내보내기는 그룹이 있으면(한 멤버 그룹 포함, 모든 그룹) 동의가 필요한 손실 `stereo_group`(`groups[e1, e2]`, `dropped`)을 `stereo_configuration` 뒤에 더한다. V2000 내보내기는 입체가 있으면 전체를 거절하는 기존 동작 그대로이고(그룹은 저장된 배치를 전제한다), CDXML·CDX 내보내기는 편집기 문서가 아닌 별도 rich 문서를 쓰므로 그룹이 없다. 가져오기에는 그룹이 없다. `chem.stereo`는 그룹이 있을 때만 정보 진단 `stereo_groups_not_examined`를 더하고 `chem.cip`·`chem.identity`·`chem.substructure`·`chem.validate`는 바뀌지 않았다(그룹만 다른 두 문서는 같은 정규 코드). 카탈로그: `document.transaction`의 하위 행이 34개에서 43개로(명령 행 24→32, 능력 행 10→11 `stereo_group`)이고 그룹 한도(중심 수만큼, `MAX_ATOMS` 2,000 이하; 번호는 int32)는 능력 행의 note에 적었다(구조화된 한도 필드는 없다). 웹은 `stereo-contract.ts`가 `groups`(있으면 검증: ID 오름차순·종류·int32 번호·해석 번호와 `label` 일치·멤버 오름차순·저장된 사면체 중심·원자당 한 그룹·`absolute` 하나·종류별 번호 유일)와 새 통지 특징 3개(`stereo_group_relation`만 `normalized` 허용)를 받아들이기만 하고 UI는 없다(이슈 #129의 나머지는 그대로이며 다른 검증기의 엄격함은 유지했다; `groups`가 없는 오래된 서비스 응답도 받아들인다). 적합성 사례 11개 추가(`stereo-enhanced-group-membership`은 대기에서 실행으로 바뀜, 합계 사례 수는 아래 집계), `suite_version` 20. 시험: `crates/application/tests/stereo_group_wire.rs` 17개(모든 거절 코드 11+1개가 와이어 사례를 갖는지 `StereoGroupError::ALL`로 확인, CONTRACT의 예시가 서비스 응답과 같은지 확인), CLI 단위 1개 확장, `scripts/contract-smoke.mjs`의 HTTP=CLI 그룹 왕복, `scripts/web-client-check.mjs`의 그룹 읽기 시험 3개. 변이 시험(`--cache` 없이, 응용 12개·웹 12개): 응용 12개 가운데 `ref-created`(같은 트랜잭션의 `$N` 참조 어긋남)는 처음 컴파일되지 않아 형을 지정해 다시 돌렸고, 12개 모두 해당 시험이 실패로 잡았다. 문서: CONTRACT.md `Stereo groups` 절(명령·거절 이유·스냅샷·번호 의미·종류·불변식·연쇄·통지 규칙·내보내기·주장하지 않는 것). 주장하지 않는 것은 P27a와 같다(AND의 비율·chiral 플래그·번호가 붙는 `absolute`·이중결합 멤버·V2000/CXSMILES 그룹 표현·CDX 258 초과 번호). 결정 필요: (1) 구조화된 한도 필드를 카탈로그에 둘지(지금은 능력 행 note만) — 권고: 한도를 읽는 클라이언트가 생길 때. (2) 결합·그룹 ID가 원자 자리에 올 때 `stereo_group_member_not_center`를 줄지 — 권고: 지금(이유 없는 `invalid_command`, 다른 명령과 같음) 유지. (3) 통지가 있으면 `partial`(`normalized`만 있어도) — 기존 입체 통지와 같게 두었다.
- P27c(웹만, Rust·계약 의미 변경 없음, 진행 중이며 P27 완료가 아니다; 형식 입출력은 P28·P29): Stereo 패널에서 향상된 입체 그룹을 보고 편집한다. 새 순수 모듈 `apps/web/src/editor/stereo-groups.ts`가 스냅샷 `stereo.groups`만으로 `Group` 칸(`no group` 또는 `e1: or2 (OR)`)과 그룹 목록(진술된 번호 대 해석 번호: `number omitted (reads as 0)`, 멤버 수, 멤버 칩)을 만들고, 선택한 원자(결합·장면 객체는 무시)에 대한 동작 7개 `Make absolute`·`Group as AND`·`Group as OR`·`Add to group`·`Remove from group`·`Merge groups`·`Split selected out`을 `planGroupRequest` 한 함수로 켜고 끄며 명령 묶음도 만든다(최신 문서와 클릭 시점의 선택으로 큐에서 다시 계산하므로 꺼진 버튼과 거절된 클릭이 어긋나지 않고, 맞지 않으면 아무것도 보내지 않고 이유를 상태줄에 쓴다). 보수적 규칙: 새 그룹은 그룹에 없는 저장된 사면체 중심에서만 만들고(이미 그룹에 있으면 이유를 말하고 `Add to group`을 안내), `Add to group`은 한 그룹의 멤버와 미배정 중심을 함께 선택했을 때만, `Merge groups`는 같은 종류 두 그룹의 멤버를 선택했을 때만(낮은 ID가 종류·번호를 유지), `Split selected out`은 한 `and`·`or` 그룹의 일부 멤버만, `Remove from group`은 어떤 그룹도 비우지 않을 때만 켜진다. 새·분할 그룹의 번호는 공용 입력칸(비우면 번호 없음)에서 읽고 `absolute`에 번호를 쓰면 끄고 이유를 말하며, 같은 종류에서 해석 번호가 이미 쓰이면(번호 없음은 0) 클라이언트가 먼저 끈다. 그룹별 `Set number`(0·음수 허용, 비정수·int32 밖은 보내지 않음)는 이미 쓰인 번호를 일부러 미리 막지 않고 서비스 거절 `stereo_group_number_taken`을 병합 안내 문장으로 보여 준다. `Delete group`은 그룹 항목마다 있다. 모든 편집은 `resolveStereo`와 같은 `mutate` 경로의 한 트랜잭션(`editGroups`, `expected_revision`, undo/redo, 재시작 재시도 동일)이고, 서비스 거절 `invalid_command`+`stereo_group_*` 이유 12개는 오류 알림에 평이한 문장으로 나가며(CONTRACT 표와 일치함을 테스트가 문서에서 읽어 확인) 거절 뒤 번호 입력은 저장된 값으로 돌아간다. 응답의 그룹 통지는 기존 `StereoNotes`가 그대로 보여 준다. `Group labels` 스위치(기본 꺼짐, 저장 안 함, `data-editor-overlay`, 포인터 무시)는 멤버 곁에 `abs`·`OR 2`·`AND 0`(해석 번호)을 그리고, 같은 원자의 CIP 라벨 지점(`labelAt`)에서 12pt 더 위(그 지점이 원자보다 위일 때) 또는 아래로 쌓아 겹치지 않으며 CIP 켜짐 여부와 무관하게 결정적이다. P29d 이전 당시 문구: "Groups are stored and edited here. The SMILES and MOL (V2000) exports of this page carry no groups and report a loss; MOL (V3000) export from this page writes them as COLLECTION entries when you choose V3000 or Auto, and reading a V3000 file with such collections creates groups. Query features, S-groups and R-groups are refused, not read. They are not compared with the drawing, and do not change CIP labels or identity. (P28b2 이후 문구; 이전에는 "not drawn into exported files yet (SMILES export reports a loss)")"와 "Not examined or unsupported: double bonds cannot be grouped; centers stored unknown cannot be members; group meaning is ignored by CIP labels, identity and substructure search." 어떤 종류에도 비율을 말하지 않고 V3000·CDX·CXSMILES 동작을 주장하지 않는다. SMILES 패널의 동의 문구에 그룹을 더했다. 확인: `web-client-check.mjs`에 순수 함수 테스트 8개(조건을 하나씩 깨뜨린 변이 12개를 각각 한 번씩 돌려 모두 실패함을 봄)와 브라우저 스모크 `stereo_groups_web`(저장→OR 생성→번호 5·0·-2→분할→중복 번호 거절→병합→제거→추가→라벨→삭제→undo/redo의 같은 그룹 ID, 각 단계마다 API 문서와 화면 일치, 콘솔 오류 없음). 스모크는 SMILES 내보내기 경로를 거치지 않았다(그룹 손실은 P27b의 계약 검사가 본다). 남은 일/미결: 그룹 종류 변경(`set_stereo_group_kind`)은 웹에 동작이 없다(그룹을 지우고 다른 종류로 다시 만든다); 둘 이상 그룹을 한 번에 지우거나 `$N`으로 한 묶음에 만들고 번호를 정하는 편집은 쓰지 않았다. 증거: STEREO-01.2(implemented, `check:test:client`).
- P28a(제공자 계층만, 진행 중이며 P28 완료가 아니다; 이 항목을 쓸 당시에는 와이어·연산이 바뀌지 않았고 `document.import`·`document.export`가 V3000을 `unsupported_version`으로 거절했다 — 와이어는 바로 아래 P28b1이 연결했고 연산 수는 27 그대로다): MOL V3000 코덱 핵심이다. `crates/providers/src/ctfile/v3000.rs`가 `M  V30 ` 접두와 `-` 이어쓰기(CRLF 입력 포함)를 읽는 논리 줄 읽기, 블록 파서(COUNTS 교차 확인, 중복·전방 참조·거대한 수·비ASCII 거절), 핵심 부분집합 쓰기(좌표 있는 원소 원자, 차수 1~4 결합, `CHG`(-15~15, CTfile 설명의 범위이며 V2000 쓰기와 같다; 밖이면 읽기는 `v3000_invalid_charge`, 쓰기는 `invalid_charge`)·`RAD`·`MASS`, 80열 안에서 토큰 사이로 잇는 이어쓰기, 빈 블록 생략, LF 줄 끝은 V2000 쓰기와 같다)를 담는다. 카운트 줄은 39자, `V3000`이 35~39열이며 쓰기는 obsolete 속성 개수 칸(31~33열)에 CTfile 설명대로 999를 쓰고(공개 ChemDraw 파일은 0이며 읽기는 0과 999만 받는다, 그 밖의 값은 `invalid_counts`; RDKit 2022.03.2가 999 형태를 읽는 것을 확인했다), COUNTS의 선택적 여섯째 수는 `REGNO=<정수>` 형태만 받고(그 밖의 형태는 `v3000_invalid_counts_line`) 손실로 알린다. `MASS` 손실은 레코드마다 한 항목(`atoms[2, 5].isotope`)으로 모은다. COUNTS의 chiral 플래그는 레코드로 읽기만 하고 해석하지 않는다(P28a 시점의 쓰기는 0이었다; V3000 쓰기는 P28b2부터 레코드의 플래그를 그대로 쓰고 V2000 쓰기만 0과 `chiral_flag` 손실이다). `COLLECTION`의 STEABS·STERAC<n>·STEREL<n>(`ATOMS=`만)은 번호를 int32 아무 값(0·음수 포함)으로 있는 그대로 `CtRecord.collections`에 싣는다(P28a 시점에는 그룹으로 매핑하지 않았고 쓰기도 거절했다; P28b2에서 V3000 쓰기가 collection을 쓰고 V2000 쓰기만 거절한다). 포트(`CtCodec`)에 `CtTab`과 `read_ctab`·`write_ctab`를 더했고 `read`·`write`는 V2000 전용 그대로다; `CtRecord`의 새 필드 `ctab`·`chiral`·`collections`는 직렬화하지 않는다. SGroup·R-group·query 원자/결합/속성·원자 parity·`VAL`·원자 대응 번호·3D·반응·한 레코드의 여러 구조는(결합 `CFG` 1~3은 P28b1에서 읽는다) 모두 닫힌 `v3000_*` 이유로 거절하고, 이유마다 진단 가족(`malformed_input`·`unsupported_feature`·`dangling_reference`·`resource_limit`, 버전은 `unsupported_format`)을 `ct_reason_family`로 대응해 둔다(CONTRACT의 V3000 절에 표). 한도: 원자 2000, 결합 4000, collection 2000, 논리 줄 16 KiB, 수 24자(제품 한도). 검사: `crates/providers/tests/ctfile_v3000.rs`(직접 쓴 고정 파일 3개, 단일 변경 거절 표 약 70행, 모든 바이트 지점 절단, 한도 경계, 정확한 바이트 쓰기·왕복), 변이 확인(개수 불일치·중복 id·전방 참조·거대한 수·이어쓰기·비ASCII·뒤따르는 데이터 등 13개가 각각 `--cache` 없이 실패함), 손으로 돌리는 `scripts/verify-v3000-rdkit.py`(RDKit 2022.03.2, 원자·전하·동위원소·라디칼·결합 종류를 양방향으로 대조하고 RDKit이 쓰는 `VAL`을 거절하는지 확인). 공개 출처가 V3000 속성 목록·이어쓰기·줄 길이 규칙을 말하지 않아 그 부분은 BIOVIA CTfile 설명과 RDKit 대조에만 근거한다. 남은 것은 P28b(레코드↔도면 투영, 결합 표시·배치·그룹 매핑, 동의 손실과 `ctab` 요청 필드, V2000으로 내리는 한계, chiral 쓰기 규칙)·P28c(웹)이고 query·SGroup 모델은 별도 설계다.
- P28b1(와이어·투영·동의 손실·적합성·문서, 진행 중이며 P28 완료가 아니다; 연산 수 27 그대로, 웹은 바뀌지 않았고 P28c): P28a 코덱을 기존 `document.import`·`document.export`에 연결했다. 가져오기는 레코드마다 카운트 줄로 V2000/V3000을 가르고(새 형식 id 없음; `mol-v2000`·`mol-v3000` 별칭은 P28b2가 더했다), 결합 `CFG` 1(쐐기)·3(해시)·2(단일 결합이면 물결, 이중 결합이면 교차)을 `set_bond_mark`와 같은 표시로 만들고(좁은 쪽은 결합 줄의 첫 원자), 쐐기·해시가 있는 중심마다 `set_configuration_from_drawing`과 같은 도메인 유도(`Drawing::derive_center`)로 배치를 저장한다. 유도가 안 되는 중심은 표시만 남기고 `stereo_unreadable` 손실(`dropped`, `stereo`)이 되며 가져오기 전체를 거절하지 않는다. 방향족 결합(유형 4)은 방향족 결합이 된다. `COLLECTION`이 있는 레코드는 이 시점에는 `v3000_collection_not_supported_yet`로 거절했다(P28b2가 그룹으로 매핑하도록 바꿨다 — 아래). COUNTS chiral 플래그 1은 의미를 주지 않고 `chiral_flag` 손실(`dropped`)로만 알린다. 내보내기는 선택 키 `ctab`(`v2000` 기본, `v3000`, `auto`: 방향족 결합이나 원자·결합 999 초과일 때만 V3000)와 `accepted_losses`(SMILES·CDX와 같은 `loss_consent_required`/`loss_digest` 흐름)를 받고, 두 형식 모두 표시를 쓴다(V2000은 결합 입체 열 1·6·4(이중 결합 3), V3000은 `CFG`; 좁은 쪽이 결합의 `end`이면 두 원자를 바꿔 쓴다). 그래서 예전 `unsupported_stereo` 거절과 적합성 사례 `stereo-molfile-export-refused`는 사라지고 `stereo-molfile-export-consent`로 바뀌었다. 동의가 필요한 손실은 표시가 보여 주지 않는 저장 배치(`stereo_configuration_not_drawn`, 이중 결합은 `stereo_bond_configuration`)와 모든 향상된 입체 그룹(`stereo_group`)이었다(P28b2 이후 `stereo_group`은 V2000에만 남는다). `chiral_flag`는 이 시점에는 0으로 쓰고 `unknown` 손실로 알렸다(V3000의 쓰기 규칙은 P28b2가 정했다 — 아래; V2000은 그대로다). V2000 읽기는 결합 입체 열 1·6(단일 결합)·4(단일 결합)·3(이중 결합)을 같은 표시와 같은 배치 유도로 읽는다(리뷰 후속; 그 밖의 값과 위상·반응 열은 계속 거절하고, V2000 원자 parity도 거절한다). `auto`는 요청 전체에 대해 한 번 정해진다(한 레코드라도 V3000이 필요하면 모두 V3000). 가져오기의 수소 불확실성 손실 문구는 형식별이다(V3000은 파일이 수소 수를 말하지 않는다는 것만 말한다). 검사: `crates/application/tests/ctfile_v3000_wire.rs`, 고쳐 쓴 `stereo_read.rs`·`stereo_wire.rs`·`stereo_group_wire.rs`, 공급자 테스트, 적합성 사례 3개 + 사례 `stereo-molfile-stereo-round-trip`(보류에서 실제 사례로: V2000 쐐기 읽기)(`stereo-molfile-export-consent`, `molfile-v3000-wedge-round-trip`, `molfile-v3000-refusals-leave-document-unchanged`, suite_version 21), 손으로 돌리는 `scripts/verify-v3000-rdkit.py`(서비스가 쓴 표시를 두 형식으로 RDKit이 읽어 낸 키랄 중심과 교차 이중 결합, RDKit이 쓴 V3000 쐐기를 Chemifree가 읽는 쪽), 변이 확인 9개(좁은 쪽 교환·`CFG` 1↔3·V2000 해시 열·`not_drawn` 판정 반전·auto의 방향족·COLLECTION 거절·동의 건너뜀·유도 저장 생략·`stereo_unreadable` 생략)가 각각 실패했다. 아직 없다: V3000 query 원자·결합과 dative 결합 투영(모델에는 있으나 이번에는 매핑하지 않았고 거절한다), (입체 collection ↔ 그룹 매핑과 chiral 규칙은 P28b2에서 끝났다), SGroup·R-group·3D·반응, V2000 원자 parity 읽기, 웹의 `ctab` 선택과 동의 단계(P28c에서 구현).
- P18 진행(#84 부분 납품, 병합 후 main CI 통과): `chem.identity`는 기록 그래프 또는 제한된 화학 모델을 선택해 canonical 코드·번호·대칭군을 계산하고, 선택한 다른 문서와 실제 검사 snapshot을 함께 비교한다. ID와 좌표는 화학적 라벨이 아니며, 대칭 원자의 번호는 서로 바뀔 수 있다. 탐색 한도 또는 미지원 상태는 부분 결과 없이 진단한다.
- P19의 별도 승인된 공개 출처 NIST snapshot은 로컬 typed loader에서 적재됐고 메탄 분자식·질량을 독립 공개 기준 범위와 대조했으며 동위원소 분포의 유한·비음수 peak를 확인했다. 이는 한 사례의 제한된 실행 확인이며 별도로 거절된 개인 질량 프로필의 호환성 검증은 아니다([기록](https://github.com/EunhakChoi/chemifree/pull/81#issuecomment-6546579774)).
- P19 진행: `chem.properties`와 웹은 분자·현재 선택·단절 성분의 분자식을 읽기 전용으로 계산한다. 평균·정확 프로필 질량과 동위원소 분포에는 검증된 외부 질량 자료가 필요하고 결과에 세대·정책·전하 보정·표시 자릿수와 누락 풍부도를 함께 기록한다. 카탈로그는 각 하위 연산의 데이터 준비 여부를 구분한다. 공개 검사는 합성 fixture를 사용한다. 별도 승인된 개인 질량 등록의 로컬 실행은 `content_invalid`로 로드를 거절해 질량 계산을 검증하지 못했다([실행 기록](https://github.com/EunhakChoi/chemifree/pull/81#issuecomment-6546349287)). 질량 표시 자릿수만 환경 설정에 저장하고 일반 정밀도는 후속으로 남는다.
- 로드맵 P13으로 연산 계약 1(CONTRACT.md "Operation contract 1")을 더했다. 연산별 요청·응답(계약 버전, 호환 프로필, 결과·진단·손실 보고·model_id), HTTP `POST /api/v1/operations`와 CLI `chemifree operations`(줄마다 JSON)가 같은 `Application::execute`를 쓰며 v1 오류 코드를 그대로 진단으로 낸다. 카탈로그(capabilities의 `operation_catalog`, 웹 capability 카드의 Operations 표)는 연산과 트랜잭션 하위 연산마다 표현 가능 여부와 실행 여부를 따로 적는다. 문서 연산과 카탈로그, P16의 제한된 `chem.validate`, P17의 방향족 검사·변환, P18의 `chem.identity`, P19의 `chem.properties`, P20·P22의 제한된 `document.import`·`document.export`가 실행된다. 다른 미구현 연산은 후속 항목과 함께 unsupported로 답하며, 검사 결과는 사용한 model_id를 담는다.
- 로드맵 P09로 화학 그래프와 문서·장면을 분리했다(CONTRACT.md "Documents", "Edits", "Document file format"). 문서는 그래프 하나(분자 `m1`: 위치 없는 원자·결합)와 페이지 하나(`p1`), 그 위의 순서 있는 분자 장면 인스턴스(`s1`, `s2`…, 별도 ID 공간·재사용 없음, 최대 20개)를 가지며 인스턴스마다 모든 원자의 위치를 정확히 하나씩 둔다. 명령은 v1에 추가했다: 인스턴스가 여럿이면 `add_atom`은 인스턴스별 `positions`, `move_atoms`는 `instance`가 필요하고(빠지거나 남으면 명령 번호와 함께 invalid_command, 변경 없음; `positions`에 같은 키가 두 번 오면 본문 자체가 잘못된 것이라 다른 잘못된 본문처럼 명령 번호 없는 invalid_request이며 HTTP·CLI 모두 contract smoke로 확인), 500개 add_atom × 인스턴스 20개처럼 큰 트랜잭션은 HTTP 256 KiB 한도를 넘을 수 있어 나누거나 CLI(1 MiB)로 보내야 한다(CONTRACT.md "Edits"), `add_instance`·`move_instance`·`delete_instance`(마지막 인스턴스 삭제 거절)가 생겼다. 원자 삭제는 모든 인스턴스의 위치를 같은 변경 집합에서 지우고, 이력 항목은 그래프·인스턴스·위치 변경을 따로 기록하되 Undo/Redo는 한 번에 되돌린다. v1 응답은 기존 필드를 그대로 두고 `atoms[].position`을 첫 인스턴스 위치로 정했으며 `molecule`·`scene`을 더했다. 저장 형식은 document·draft 모두 version 2이고, version 1 파일·초안은 읽을 때 메모리에서 `s1` 하나로 옮긴다(ID·revision·제목·undo/redo 유지, 이동만 한 항목은 위치 변경만). v2는 원자 추가·삭제를 원자+위치 두 변경으로 세므로 v1 이력이 v2 한도(100 000 변경)를 넘을 수 있고, 그때는 편집과 같이 오래된 undo부터 잘라낸다(잘린 항목은 되돌릴 수 없고 원래 바이트는 첫 저장 때 migrated/에 남음, providers 테스트로 고정). 읽기는 쓰지 않으며, version 1 파일을 처음 덮어쓰는 저장은 그 바이트를 `migrated/<id>.v1.json`에 먼저 flush해 둔다. 사본은 덮어쓰지 않는다: 같은 ID로 다른 바이트의 version 1 파일이 다시 저장되면 다음 빈 이름(`<id>.v1.2.json`, `.v1.3.json`…)에 두고, 이미 같은 바이트가 남아 있으면 새로 쓰지 않는다. 다른 버전은 이유와 함께 unreadable로 거절하고 건드리지 않는다. 웹은 인스턴스마다 그림을 그리고 Duplicate placement(마지막 인스턴스를 복사해 그만큼 비켜 놓으므로 반복해도 겹치지 않음)·이동 버튼·삭제를 두며, 원자 끌기는 시작한 인스턴스에서만 옮긴다. 인스턴스가 여럿일 때 새 원자의 다른 인스턴스 위치는 결합 상대 기준이다: 기존 원자에 `bond_to`하면 그 원자가 각 인스턴스에서 옮겨진 만큼, 같은 트랜잭션의 앞선 새 원자(`$N`)에 결합하면 그 원자에 고른 위치에서 같은 간격만큼, 결합 없는 첫 원자만 클릭 지점에서 가장 가까운 원자의 차이만큼 옮긴다. 그래서 결합 길이·방향이 모든 인스턴스에서 같다(UI 정책, core 규칙 아님, web-client-check로 확인). 연산 카탈로그의 하위 연산은 명령 행과 기능 행으로 나뉘며, 기능 행은 그것을 수행하는 명령을 `commands`로 적는다(`scene_placement` → add_instance·move_instance·delete_instance; P09 당시 P10 행들은 `[]`였고 P10에서 executable(표현만)이 되어 수행 명령을 적는다; contract 1 안에서 추가된 선택 필드). 당시에는 화학 계산이 없었고 문서당 그래프는 하나였으며, 여러 그래프·그룹·페이지→인스턴스 밖의 포함 트리·다른 장면 객체·외부 참조는 후속(P11 등)이다.
- 로드맵 P10으로 원자·결합의 기록 상태를 더했다(CONTRACT.md "Documents", "Edits", "Errors", "Document file format"). 원자는 원소 또는 query 원자(`*` any, `A` any_heavy, `Q` heteroatom, `X` halogen, 서로 다른 원소 1–10개 목록과 `negated`)이고, 수소 상태(`inferred` 기본값·개수 없음, `unknown`, `specified` 0–16), 라디칼(none·singlet·doublet·triplet·unknown), attachment point(오름차순·중복 없는 1–4)를 가진다. query 원자는 전하 0·동위원소 없음이며 v1 보기의 `element`에는 기호 대신 라벨(`*`, `![N,O]` 등)이 들어가므로 `kind`를 먼저 읽는다. 결합 차수에 aromatic·dative(begin이 공여체)·query(any 또는 single/double/triple/aromatic 중복 없는 목록)·unknown을 더했다. 모두 v1 안에서 추가한 선택 필드이며 add_atom·update_atom·add_bond·update_bond가 설정하고 Undo/Redo가 전부 되돌린다. 편집·불러온 파일·이력에 같은 규칙을 적용하고, 거절되는 조합은 명령 번호와 고정 `reason` 코드(hydrogen_count_out_of_range, query_atom_charge, query_atom_isotope, query_list_invalid, bond_query_invalid, bond_query_missing, bond_query_unexpected, attachment_points_invalid, atom_kind_conflict)를 가진 invalid_command로 v1 envelope와 연산 진단 `details`에 같이 실린다(HTTP·CLI 같은 reason·메시지, contract smoke로 확인). 형식이 틀린 값은 그대로 reason 없는 invalid_request다. 저장 형식은 version 3(압축 JSON: providers 테스트가 이력 100개 항목 × 명령 500개로 원자를 가장 넓은 원소↔query 상태 사이에서 뒤집은 50 000개 변경(트랜잭션으로 도달 가능한 최대)을 써서 문서·초안 모두 약 23 MB로 읽기 한도 64 MiB 안임을 확인, 들여쓰기 JSON은 68 MB로 실패. 100 000개 변경을 그런 상태로 채운 경우는 약 46 MB로 추정할 뿐 검사하지 않음)이고 version 1·2 파일·초안은 기본 상태로 이력과 함께 옮기며, 첫 덮어쓰기 저장 전에 `migrated/<id>.v2.json`(번호 사본, 같은 바이트 중복 없음)에 원래 바이트를 남긴다. 알 수 없는 버전은 거절하고 건드리지 않는다. 연산 카탈로그의 P10 기능 행 다섯 개는 `commands`를 가진 executable(표현만)이 되었고 `chem.validate`는 not_implemented 그대로다. CLI 텍스트 출력도 상태를 보여 준다. 웹은 원자마다 라벨 배치 하나(기호·query 라벨(목록은 캔버스에서 원소 3개 뒤 "…"), 명시·미상 수소와 개수, 동위원소·전하, 위 라디칼 점, 아래 `ap1,3`)를 계산하고 그 상자 하나로 결합 자르기(상자 밖 2pt에서 멈춤, 공간이 3pt보다 작으면 가운데 3pt 획, 뒤집히거나 사라지지 않음)·보기 상자·적중 판정(원자 중심 9pt 안 또는 라벨 상자 안)을 한다. 글자는 늘이거나 줄이지 않고 원래 폭으로 그린다: 기호와 그 앞뒤 글자는 이어 그리는 텍스트 하나이고, 기호의 예약 폭이 원자 중심에 오도록 놓으며(기호는 앞뒤 글자의 예약 폭과 실제 폭 차이의 절반, 1pt 미만만큼 어긋남), 예약 폭은 번들 글꼴(Geist)과 sans-serif 대체 글꼴의 글자별 advance를 Chromium에서 잰 상한이다(다른 글꼴은 더 넓을 수 있음). 같은 상태·결합 여부·쪽의 원자는 라벨 배치 객체 하나를 공유하고, 결합 획은 배치마다 문서가 바뀔 때만 계산하며 호버·선택은 결합·라벨 층을 다시 그리지 않는다. 배치가 여럿이면 테두리와 ID가 보기 상자 안에 들고 접근성 이름에 배치(`… in s2`)가 붙는다. 결합이 오른쪽으로 기울면 명시 수소는 기호 왼쪽(`H3C`)에 둔다. 상태를 기록한 결합 탄소는 라벨을 보이고 inferred 수소는 아무것도 더하지 않는다. 결합 종류는 모양(aromatic 실선+점선(8원자 이하 고리에 든 결합은 그 결합을 지나는 가장 작은 고리의 중심 쪽(융합 결합은 어느 고리든), 그래서 결합을 그린 방향·치환기와 상관없이 고리 안쪽, 고리 밖 결합은 양 끝 원자의 다른 이웃이 더 많은 쪽; 고리 탐색은 문서마다 한 번 하고 배치들이 공유; 맨 꼭짓점에서 줄임), dative 끝 쪽 화살표, query 점선, unknown 지그재그)과 접근성 이름으로 구별한다. 결합 도구는 언제나 끌기 시작점에서 결합을 시작하므로 dative의 공여체는 시작한 원자·점이다(빈 곳에서 원자로 끌면 원자를 추가한 뒤 그 원자에서 결합, 반대 방향의 기존 결합 위로 그리면 같은 트랜잭션에서 지우고 다시 추가해 결합 ID가 바뀜). 인스펙터 편집은 요청이 실행될 때의 최신 문서로 만들어(query 설정 시 전하·동위원소를 함께 지움, query 원자에는 전하·동위원소를 보내지 않음, 입력한 query 목록과 not은 서로의 최신 값을 유지) 빠른 연속 입력이 거절되지 않는다. 웹 클라이언트는 상태가 있는 응답과 이전 응답을 모두 받고(이전 응답은 기본값으로 채움) 일부만 있거나 섞인 응답은 거절한다. 당시에는 표현만 했으며 계산은 후속 단계로 남았다(MODEL-02.rest, P16 등).
- HTML 설계(architecture.html)는 scaffold 코드 기준 119f477의 스냅숏이며, 상단에 이후 변경 안내를 추가했다. 현재 계약은 CONTRACT.md가, 현재 코드 구조와 구조 결정은 ARCHITECTURE.md가 기준이다.
- P11 장면 핵심은 #34로 병합됐고 포함 트리(그룹·선·사각형·화살표), 객체·원자·결합에 대한 독립적인 방향 참조, 선택 snapshot과 이력을 연결한다. 참조 소유자가 살아 있으면 대상 삭제는 거절되며 참조 해제와 삭제를 한 트랜잭션으로 묶을 수 있다. version 4 문서·초안으로 저장하고 version 1–3은 이력과 함께 메모리에서 이전하며, 첫 덮어쓰기 전에 원본 문서 바이트를 `migrated/`에 보관한다. 이전 초안을 복구할 때도 원본 초안 바이트를 별도로 보관하며 명시적인 폐기는 사본을 만들지 않는다. P09·P10 설명의 저장 형식과 미구현 항목은 해당 작업 당시의 기록이며 현재 계약은 CONTRACT.md를 따른다. 이 항목의 PR·리뷰·병합 상태는 GitHub와 review-history-batch2.md를 확인한다. P11 당시에는 화학 계산과 반응 의미를 구현하지 않았다.
- P28b2(향상된 입체 그룹 ↔ V3000 COLLECTION, chiral 플래그 규칙, 형식 id 별칭, 진행 중이며 P28 완료가 아니다; 연산 수 27 그대로, 웹은 P28c): 내보내기(V3000만)는 그룹마다 `COLLECTION` 항목 하나를 쓴다 — `absolute`는 `MDLV30/STEABS`, `and`는 `STERAC<n>`, `or`는 `STEREL<n>`이고 `ATOMS=(개수 i1 i2 ...)`는 파일 원자 번호의 오름차순이다. `n`은 그룹의 해석된 번호를 있는 그대로 쓴다(번호 없음은 0, 0·음수·int32 아무 값 그대로; P27 불변식이 종류별로 번호를 유일하게 하므로 이름이 겹치지 않는다). 순서는 absolute, `and` 번호순, `or` 번호순이고 80열을 넘으면 P28a의 이어쓰기를 쓴다. **chiral 쓰기 규칙(보수적 제품 규칙)**: COUNTS chiral은 도면에 absolute 그룹이 있을 때만 1이고 아니면 0이다. 저장된 사면체 배치가 있으나 어떤 그룹에도 속하지 않은 중심은 파일에 향상된 입체 진술이 없다 — Chemifree는 진술을 지어내지 않으며, 동의가 필요한 손실 `stereo_ungrouped_centers`(`unknown`, `stereo`, `records[N].atoms[a1, ...]`)로 알린다. 공개 ChemDraw 쓰기 프로그램은 그런 중심을 STEABS에 넣고 플래그를 세는 것으로 관찰되지만 이는 의도적인 제품 선택이며 다른 읽기 프로그램의 해석에 대한 주장이 아니다. 그룹 없이 쐐기와 저장 배치만 있는 도면도 V3000 내보내기에 `accepted_losses`가 필요해졌다(b1에서는 필요 없었다 — 리뷰어가 볼 점). 그룹 식별자 `e1..`은 파일에 없으므로 동의 불필요 정보 손실 `stereo_group_identity`(`dropped`)가 알린다. V2000은 `stereo_group` 동의 손실과 `chiral_flag` `unknown` 손실이 그대로다(V3000에서는 `stereo_group`과 `chiral_flag` 손실이 사라졌다). 가져오기는 같은 트랜잭션에서 배치 유도 다음에 collection마다 `create_stereo_group`을 만든다(STEABS는 번호 없음, STERAC/STEREL은 적힌 번호 그대로, int32 아무 값; int32를 넘으면 `v3000_invalid_collection`). 멤버는 이번 가져오기에서 표시로 사면체 배치가 유도된 원자여야 하며 아니면(일반 원자, 유도 안 되는 중심, 물결 중심=`unknown`) 파일 전체를 `v3000_collection_member_not_stereocenter`로 거절한다(보수적 선택: 멤버를 버리면 어떤 중심이 같은 집합인지가 바뀐다). 닫힌 거절 이유: `v3000_empty_collection`, `v3000_duplicate_collection`(STEABS 둘, 또는 같은 종류·번호 둘 — 병합이 아니라 중복으로 본다), `v3000_collection_atom_shared`, `v3000_duplicate_index`, `v3000_unknown_atom_index`(전방 참조 포함); 전부 `ct_reason_family`에 가족이 대응되며 CONTRACT에 표가 있다. 이미 그룹이 있는 문서에 덧붙이면 absolute는 문서의 absolute 그룹에 합쳐지고(`stereo_group_merged`, `normalized`) `and`/`or` 번호가 이미 쓰이면 쓰이는 모든 번호 위의 1부터 세어 가장 작은 빈 양수 번호(문서의 번호와 파일이 적은 번호를 모두 센다; 양수가 다 차면 `resource_limit`로 거절)로 바꾸고 `stereo_group_number`(`normalized`)로 알리며 그룹은 따로 둔다; 조용한 병합도 멤버 손실도 없다. 실패하면 문서와 revision은 그대로다(테스트). 형식 id `mol-v2000`·`mol-v3000`은 `mol`의 별칭이다: 내보내기에서는 방언을 정하고 다른 `ctab`(또는 `auto`)와 충돌하면 `format_ctab_conflict`로 거절하며, 가져오기에서는 선택한 레코드가 그 방언이 아니면 같은 이유로 거절한다. 검사: `crates/application/tests/ctfile_v3000_groups.rs`(12개: 종류·번호 왕복(-128, 생략=0, 258, ±int32 끝), 바이트, chiral 규칙, 동의, 닫힌 거절과 불변, 덧붙이기 충돌·합침, 분할·병합 뒤 partition, V2000 동의, 화학 응답 불변, 별칭), 공급자 테스트(검증·쓰기), 적합성 사례 3개 추가 + 2개 수정(suite_version 22), 계약 스모크, 손으로 돌리는 `scripts/verify-v3000-rdkit.py`(RDKit 2022.03.2로 partition만 양방향 비교; RDKit은 음수 STERAC 번호 collection을 건너뛰므로 번호의 기준으로 쓰지 않는다), 변이 확인 20개(application 12·공급자 8, 손으로 고쳐 돌렸고 `--cache` 없이 각각 실패) + 적합성 3개 + RDKit 스크립트 1개. 리뷰 후속: 형식 id 별칭은 요청 지문(재생 판정)에 방언을 포함하고, 잘못된 `ctab` 값은 충돌이 아니라 매개변수 오류이며, `ctab: auto`는 그룹이 있으면 V3000을 고르고, 배치를 전혀 읽지 못한 레코드의 collection은 원자 탓이 아니라 `v3000_collection_drawing_unreadable`로 거절하며, 번호 바꿈은 1부터의 가장 작은 빈 양수다(음수 번호는 그대로 쓰되 RDKit 2022.03.2 등 일부 읽기 프로그램은 음수 collection을 건너뛴다). 아직 없다: V3000 query 원자·결합과 dative 투영, V2000·CDX·CXSMILES의 그룹 매핑(P29), SGroup·R-group. 라운드 3: V3000 내보내기는 그룹 구성원이 쓰이는 쐐기/해시 그림에서 사면체 배치를 유도하지 못하면(마크 없는 저장 배치, 물결 마크) `v3000_group_member_not_drawn`(계열 `unsupported_feature`, 구성원 원자 나열)으로 거절한다; 동의로 풀 수 없고 문서는 그대로이며, 가져오기의 구성원 검사와 같은 유도를 쓴다. V2000은 그대로.
- P28c(웹만, Rust·계약 의미 변경 없음, 진행 중이며 P28 완료가 아니다; 연산 수 27 그대로): MOL·SDF 패널에 버전 선택(V2000 기본·V3000·Auto)을 더해 `ctab` 키로 보낸다(클라이언트 정책, 문서에 저장하지 않음). 결과에 `result.ctab`로 기록된 방언을 보인다. 동의가 필요한 손실(V2000의 그룹, V3000의 그룹 밖 중심, 표시가 보여 주지 않는 배치)은 평이한 문장으로 나열하고 명시적 수락 뒤에야 `accepted_losses`(다이제스트)로 다시 보내며, 다이제스트가 바뀌면(`loss_consent_changed`) 이전 수락을 버리고 새 손실을 다시 보인다. 동의 전에는 내려받기가 없다. V3000 거절 이유는 계약의 이유 표마다 문장이나 일반 대체 문장이 있다(`apps/web/src/lib/ct-conversion.ts`, 표와 대조하는 `test:client`). V3000 파일 가져오기는 기존 파일·미리보기 경로이며 collection은 Stereo 패널에 그룹으로 나타난다. Stereo 패널 그룹 문장은 V3000(또는 Auto) 내보내기가 그룹을 쓰고 V2000·SMILES는 쓰지 않는다고 말한다. query·SGroup·R-group은 지원하지 않고 거절된다. 근거는 `test:client`와 변이 확인이며 브라우저 스모크 시나리오(`ctfile_v3000_version_consent_roundtrip`)는 보조다.
- P29a(코드 이동만, 동작·와이어·계약 의미·카탈로그 변경 없음, P29 완료가 아니다): `crates/application/src/ct_projection.rs`의 형식 독립 입체 투영을 `crates/application/src/stereo_projection.rs`로 옮겼다 — 표시·위치에서 배치를 유도하는 `derived_configurations`(경로 접두사를 호출자가 준다), 저장 배치와 `쓰인 위치`로 그린 도면을 견주는 동의 비교 `stored_not_drawn`, 그룹 매핑 `group_commands`(중립 입력 `GroupInput`, 거절은 `GroupFault`로 돌려주고 이유 코드·문장은 코덱이 붙인다), `free_number`, `is_tetrahedral`, `undrawn_group_members`, 내보내기 쪽 그룹 나열 `listed_groups`. 쓰인 위치의 반올림은 매개변수(`impl Fn(Point) -> Point`)이며 MOL은 기존 4자리 `written_point`를 넘겨 출력이 바이트 단위로 같다. `ct_projection.rs`에는 MOL 접착 코드(`CtRecord`·`CtCollection` 변환, `v3000_*` 이유 문장, 동의 손실 문구)만 남는다. 새 검사는 중립 모듈 단위 테스트 9개(이동 2개 포함)로, MOL이 아닌 격자(0.01점·100점)로 같은 도면이 동의를 요구하는지 확인하고 변이 4개가 각각 실패했다. 형식 기능은 추가하지 않았다: CDXML·CDX·SMILES 입체는 여전히 구현되지 않았고(P29b 이후), 위 문장들은 그대로 참이다.
- P29b(CDXML·CDX **가져오기만**: 결합 표시, 표시에서 유도한 배치, 향상된 입체 그룹, 원자 힌트; 진행 중이며 P29 완료가 아니다; 연산 수 27 그대로, 웹 변경 없음): `crates/application/src/interchange_projection/stereo.rs`(새 파일)가 리치 트리가 보존하는 불투명 속성을 공개 근거가 확인하는 것만 읽는다. **CDXML**: 결합 `Display`는 공개 Bond_Display 페이지의 값 15개(0 Solid, 1 Dash, 2 Hash, 3·4 WedgedHashBegin/End, 5 Bold, 6·7 WedgeBegin/End, 8 Wavy, 9·10 HollowWedgeBegin/End, 11·12 WavyWedgeBegin/End, 13 Dot, 14 DashDot; 값이 없으면 Solid)이며(CDXML은 이름, 바이너리는 INT16 번호, 하나의 표를 공유) `Display2`는 목록의 이름만 인정하고 `...Begin`은 B 원자, `...End`는 E 원자가 뾰족한 끝이다(공개 fixture에서 확인); 단일 결합의 쐐기·해시 쐐기·물결은 표시가 되고, Solid는 일반 결합, Bold·Dash·Dot·DashDot은 일반 결합과 동의 불필요 손실 `bond_display`(Bold·Dash를 마크로 바꾸지 않는 것은 의도이며 공개 페이지가 입체를 말하지 않기 때문이다), 이중결합의 Wavy는 공개 페이지대로 crossed 마크, Hash·HollowWedge*·WavyWedge*와 단일이 아닌 결합의 표시와 `Display2`의 표시 값은 일반 결합으로 가져오되 동의 필요 손실 `stereo_mark_unplaceable`(와이어에는 `consent`가 없고 `create`는 어떤 손실이든 `accept_loss`가 필요하다), 목록 밖 값(0–14 밖의 번호, 철자·대소문자 변형 포함)은 `unsupported_bond`로, 두 바이트가 아닌 바이너리 Display는 `invalid_stereo_attribute`로 거절한다. `DoublePosition`·결합 `CIP`는 공개 철자가 없어 거절 유지. 원자 `Geometry="Tetrahedral"`·`BondOrdering`·`AS`는 형식만 검사해 저장하지 않고 손실(`stereo_geometry`·`bond_ordering`·`cip_label_not_stored`)로 알린다(CIP 라벨은 해석·비교·저장하지 않는다). `EnhancedStereoType`(Unspecified·None·Absolute·Or·And)과 `EnhancedStereoGroupNum`(CDXML 속성 철자; `...Number`는 자동화 속성 이름이라 거절)은 같은 종류·번호가 한 그룹이고 번호는 int32 그대로, 생략은 0이며 명시한 0과 같은 그룹, Absolute는 번호 없음, Or 1과 And 1은 별개, Or 2와 Or 258은 두 그룹이다. **CDX 바이너리**: 원자 태그 `0430`(한 바이트, 7=사면체)·`0431`(32비트 항목)·`0437`(CIP 힌트)·`0446`(한 바이트)·`0447`(두 바이트 리틀엔디언을 **부호 없는 16비트**로 읽어 128과 258이 그대로)만 읽는다; 다른 프로그램 읽기 프로그램이 258을 2로, 128을 -128로 읽는 것은 그 프로그램의 관찰된 동작이지 형식 한계가 아니며 복제하지 않았다. **결합 Display `0x0601`(INT16)은 공개 Bond_Display 페이지가 확인해 CDXML과 같은 표로 읽는다. Display2·DoublePosition의 CDX 태그 번호는 사용한 두 공개 페이지에 없어 추측하지 않았다**: 그 속성(`0x0602`·`0x0603`)이 있는 결합은 예전처럼 `unsupported_bond`로 거절한다. CDX 점은 y,x 순서(제공자 읽기·쓰기가 일치)이고 CDXML `p`는 `x y`이며, 같은 (S) 중심을 두 형식으로 그려 `chem.cip`이 같은 라벨을 내는 시험이 있다(전치 의심은 재현되지 않았다). 표시가 하나도 없는 조각의 그룹 멤버는 "표시가 없어 배치를 유도할 수 없다"고 말하고 `stereo_group_member_not_stereocenter`로 거절한다. 비사면체 `Geometry`는 `unsupported_geometry`(`unsupported_feature`)이며 형식 오류는 속성 경로를 이름 붙여 `invalid_stereo_attribute`다. 원자 CIP 태그 `0437`(INT8, CDXML `AS`)은 공개 Atom_CIPStereochemistry 페이지의 값(0 U, 1 N, 2 R, 3 S, 4 r, 5 s, 6 u)으로 CDXML `AS`처럼 읽는다: 힌트일 뿐 저장·비교·배치 유도에 쓰지 않고 `cip_label_not_stored`로 알리며, 너비(한 바이트)를 먼저, 그다음 값 범위를 검사해 어긋나면 `invalid_stereo_attribute`다. BondOrdering `0431`은 CDXObjectID 페이지대로 개수 접두 없는 32비트 항목이며 2+4n 길이는 거절한다. 배치는 MOL과 같은 중립 투영(`stereo_projection::derived_configurations_at`, 손실 경로를 호출자가 정하도록 일반화; MOL 래퍼 `derived_configurations`는 바이트 단위로 같다)으로 같은 트랜잭션에서 유도하고(유도 안 되는 중심은 표시를 유지하고 `stereo_unreadable`), 그룹은 `stereo_projection::group_commands`로 `create_stereo_group`을 만들며 멤버가 유도된 사면체 중심이 아니면 파일 전체를 `stereo_group_member_not_stereocenter`(`details.family` `malformed_input`)로, 표시를 아예 읽지 못했으면 `stereo_group_drawing_unreadable`(`unsupported_feature`)로 거절하고 잘못된 속성은 `invalid_stereo_attribute`(`malformed_input`)로 거절한다(가져오기는 항상 새 문서를 만들므로 거절하면 아무것도 만들어지지 않는다). 이중결합 E/Z는 유도·저장하지 않고 기존 `double_bond_stereo` 손실이 계속 알린다. 검사: `crates/application/tests/cdxml_stereo_import.rs`(30개: 공유 corpus 23개 그림을 CDXML로 그려 손으로 적은 배치와 대조, Begin/End, 표시값·동의 손실 모양, 힌트, 그룹(Or 1/And 1, 생략·0·127·128·258·음수·i32 끝), 거절, CDX 원자 태그), `interchange_projection/stereo.rs` 단위 테스트 17개와 `interchange_projection.rs` 2개(CDX 0447 바이트 읽기), 적합성 사례 2개(`suite_version` 23), 손으로 돌리는 `scripts/verify-cdxml-rdkit.py`(RDKit 2022.03.2에는 CDXML 읽기가 없어 스크립트가 자체 파서로 CDXML을 읽고 molblock을 만들어 RDKit 입체와 비교; 36개 읽기 일치), 변이 확인 29개(application 28개와 적합성 1개, 손으로 고쳐 돌렸고 `--cache` 없이 각각 실패). 아직 없다(P29b 당시): CDXML·CDX 내보내기, 바이너리 CDX의 Display2, SMILES `@`·`/`·`\`와 CXSMILES, 이중결합 유도, `DoublePosition`. 이 중 SMILES `@`·`@@`와 CXSMILES 그룹 읽기는 P29c가 더했다.
- P29c(SMILES·CXSMILES **읽기만**; 진행 중이며 P29 완료가 아니다; 연산 수 27 그대로, 웹은 SMILES 패널 문구 한 문장만 바뀜): `crates/providers/src/smiles/stereo.rs`(새 파일)가 괄호 원자의 `@`·`@@`를 이웃 순서로 풀고(OpenSMILES 3.8.2: 앞 원자, 괄호 `H`, 같은 원자에 쓴 고리 번호를 쓴 순서대로(여는 쪽은 나중에 닫는 원자가 그 자리), 그다음 가지·사슬; 원자가 성분의 첫 원자면 H가 맨 앞) `crates/application/src/operations/smiles.rs`가 `set_atom_configuration`과 같은 명령으로 저장한다. 결합 표시는 없다(좌표가 없다). 이웃이 4개이고 H가 없거나, 이웃이 3개이고 괄호 H가 하나일 때만 읽고 도메인의 `fourth_position`이 자리를 인정해야 한다. 거절(코드는 `SmilesCode` 표와 CONTRACT 표, `details.family`는 class의 닫힌 진단 계열): `stereo_center_unsupported_here`(고립 전자쌍이 넷째 자리인 `[S@](=O)(C)CC`는 읽은 OpenSMILES 본문이 그 자리를 정의하지 않아 추측하지 않고 거절, 방향족 원자, 원자가 모델이 사면체 이웃 집합을 주지 않는 원자), `stereo_neighbor_count`, `stereo_class_unsupported`(`@TH`·`@AL`·`@SP`·`@TB`·`@OH` 숫자까지), `directional_bond_unsupported`(`/`·`\`: 도메인은 이중결합 배치를 담을 수 있으나 공액 사슬·고리 닫힘·이중결합이 없는 방향 결합의 해석이 별도 작업이라 읽지 않고 거절; 결정 필요는 보고서 참조). 옛 `stereo_unsupported`는 없앴다(코드 표, `SmilesCode::ALL`, `smiles_doc_claims.rs`, `format_wording.rs`, 패널 문구, RDKit 스크립트, 적합성 사례 갱신). `crates/providers/src/smiles/cx.rs`는 공백 뒤 `|…|` 블록의 `a:`·`o<n>:`·`&<n>:`만 읽는다(문법은 RDKit Book "Support for Enhanced Stereochemistry" 예시가 유일한 근거; 번호 없는 `o:`·`&:`는 그 페이지에 없어 거절; 같은 종류·번호는 한 그룹; 원자 번호는 0부터 글자 순서, 고리 닫힘은 원자를 만들지 않고 점 뒤 성분이 이어서 센다). 다른 필드는 `cxsmiles_field_unsupported`(필드 위치), 잘못된 블록은 `cxsmiles_malformed`, 범위 밖 `cxsmiles_atom_out_of_range`, 표 없는 원자 `cxsmiles_group_member_not_stereocenter`, 중복 `cxsmiles_member_repeated`. 그룹 없는 표는 진술도 손실도 없고 chiral 플래그는 만들지 않는다. 그룹은 `stereo_projection::group_commands`로 P27 그룹이 된다. 원자·결합·배치·그룹 명령 합이 500을 넘으면 `command_limit`, 한 트랜잭션이라 거절이면 문서·리비전이 그대로다. 검증: `providers/tests/smiles_stereo.rs`(손으로 푼 이웃 순서·거절 span·CX 필드, 변이로 각 술어 확인), `application/tests/smiles_stereo_import.rs`, 적합성 `smiles-stereo-read-configuration-and-groups`·`smiles-stereo-read-refusals-change-nothing`(suite_version 24), `scripts/verify-smiles-stereo-rdkit.py`(수동, RDKit 2026.09.1이 CIP 라벨과 그룹 partition을 따로 구해 `chem.cip`·스냅샷과 원자별 대조, 고정 사례 전부 일치; 2022.03.2에는 이 라벨러와 CX 그룹 필드가 없어 쓰지 않았다). 아직 없다: SMILES·CXSMILES 입체 쓰기와 왕복, `/`·`\` 읽기, 고립 전자쌍 중심, `@TH` 등 부류, 다른 CX 필드.
- P29c2a(SMILES 방향 결합 `/`·`\` **읽기만**; 진행 중이며 P29 완료가 아니다; 연산 수 27·웹 구조·스키마·의존성 그대로, SMILES 패널 문구 한 문장과 형식 설명 문구만 바뀜): `crates/providers/src/smiles/double_bonds.rs`(새 파일)가 `/`·`\`를 저장 이중결합 배치(`DoubleBondState::Relative`, 표시 없음)로 읽고 `crates/application/src/operations/smiles.rs`가 `SmilesStereo.double_bonds`를 `set_bond_configuration`과 같은 명령으로 저장한다(배치마다 500 명령 한도에 1씩). 규칙(OpenSMILES "Cis/Trans Configuration of Double Bonds"·"Partial Stereochemistry", 고리 8원자 한도는 RDKit Book "Stereogenic bonds"만 근거): 표시는 텍스트에서 왼쪽 원자 기준이라 `F/C=C/F`·`C(\F)=C/F`는 trans, 이중결합마다 자기 이웃 표시로 따로 읽음(`C/C=C/C=C/C` 공액 가능), 한 끝의 두 표시는 반대편일 때만 허용, 끝은 중성 C(다른 이웃 ≤2)·중성 N(다른 이웃 1), 고리 이중결합은 8원자 이상(결합을 지나는 최단 고리, 7결합에서 멈추는 탐색). 승인된 예외: 한 끝에만 표시가 있고 그 표시가 전부 완전히 표시된 이웃 이중결합이 읽는 결합이면(`C/C=C/C=CC`, 카르보닐) 기록도 손실도 없다. 거절(span은 표시, 가장 앞선 표시를 보고): `directional_bond_conflict`(chemistry), `_incomplete`·`_without_double_bond`(syntax), `_small_ring`·`_cumulated`·`_end_unsupported`(unsupported), `directional_bond_unsupported`는 좁혀서 유지(고리 닫힘 숫자 위 표시, 방향족 고리 결합 위 표시). `/=`는 `repeated_bond_symbol`. 쓰기는 안 바뀐다: `/`·`\`를 쓰지 않으며 가져온 배치를 기록형으로 내보내면 `stereo_configuration` 동의가 필요하고 canonical은 입체 없음. 저장된 8원자 이상 고리 배치는 `chem.cip`이 "해당 없음"이 아니라 라벨(예 `Z`)을 붙이고, `stereogenic` 스캔만 표시 없는 고리 이중결합을 건너뛴다(CIP는 이 단계에서 안 바꿈). 새 손실 없음(재생 응답 동일). 검증: `providers/tests/smiles_double_bonds.rs`(손으로 푼 값, 변이로 각 술어 확인), `application/tests/smiles_stereo_import.rs`, 적합성 `smiles-directional-bond-read-configuration`·`smiles-directional-bond-refusals-change-nothing`(suite_version 32), `scripts/verify-smiles-stereo-rdkit.py`(수동, RDKit 2026.09.1이 3D 임베딩 이면각으로 cis/trans를, `rdCIPLabeler`로 E/Z를 구해 저장 배치·`chem.cip`과 대조). 쓰기는 P29c2b가 더했다(바로 아래 항목).
- P29d(기록형 SMILES 입체 쓰기): 기록된 사면체 배치를 실제 출력 순서의 `@`·`@@`로 쓰고 CXSMILES 향상 입체 그룹을 함께 쓴다. 되읽어 배치와 그룹을 비교한다. 결합 표시·지원하지 않는 배치·쓸 수 없는 그룹은 동의가 필요한 손실이다. 음수 그룹 번호는 사용하지 않은 양수로 바꾸고 번호 생략은 0으로 써 정규화를 보고한다. canonical은 계속 입체를 쓰지 않고 손실 동의를 요구한다. `/`·`\` 읽기는 후속이다. P29e·f가 도면 내보내기와 웹을 연결했고 P29g에서 문서화된 bounded 프로필 완료를 확인했다. 방향 결합 P29c2는 열린 P21의 후속이다.
- P29c2b(기록형 SMILES 방향 결합 `/`·`\` **쓰기**; 진행 중이며 P29 완료 선언을 바꾸지 않는다; 스키마·의존성·오류 코드·연산 수 그대로, SMILES 패널 문구 한 문장과 형식 설명 문구만 바뀜): `crates/providers/src/smiles/double_bond_write.rs`(새 파일)가 저장된 이중결합 배치(`Relative`)를 최소 표시로 쓴다. 결합마다 한 끝에 표시 결합 하나(이웃 이중결합이 이미 표시한 결합은 재사용, 아니면 텍스트 도달 순서의 첫 비-고리닫힘 이웃, 고리 닫힘 숫자에는 절대 표시하지 않음). 기호는 실제 쓰기 순서에서 계산한다: 판독 규칙(`Mark::side_from`)의 역함수 `Mark::toward`를 `double_bonds.rs`에서 공유하고 `emit.rs`가 `Link.mark`(begin이 먼저 쓰일 때의 기호)를 걷는 순서에 맞춰 뒤집는다. 아무것도 정하지 않으면 텍스트의 첫 표시는 `/`(그래서 `F\C=C\F`는 `F/C=C/F`로 쓰임, 같은 분자). 배치는 결합 ID 순 탐욕: 이미 놓은 표시와 모순되지 않고, 놓은 표시 때문에 **양 끝이 표시된** 이중결합이 저장되지 않았거나(미설정·`Unknown`·이미 뺀 것) 저장된 관계와 다르면 그 배치를 뺀다(한 끝만 표시된 이중결합은 읽기 쪽 예외로 무해). 한 끝의 두 표시가 같은 편이어도 뺀다. 예: `CC=CC=CC=CC`에서 바깥 둘만 저장하면 첫째만 쓰이고(`C/C=C/C=CC=CC`) 둘째는 가운데를 표시하게 되어 빠진다. 어느 것이 빠지는지는 결합 ID가 정하며 매번 같다. 빠지는 경우(기존 손실 `stereo_configuration`, `bonds[bN]`, `dropped`, `stereo`, 동의 필요, 이유 문구가 원인을 말함): `Unknown`; 판독기가 거절할 텍스트(누적·방향족·전하·C/N 아닌 끝·이웃 과다 — 명시 H 원자와 **괄호 H도 이웃으로 셈**, 8원자 미만 고리: 읽기 쪽 `Topology::write_fault`가 같은 판정을 재사용하며 쓰일 텍스트의 H 표기를 기준으로 함); 표시할 결합이 없는 끝(참조가 암시 H·고립 전자쌍이거나 다른 이웃이 전부 고리 닫힘); 위 모순. 동의 후에는 그 결합에만 표시가 없다. 쓴 텍스트를 같은 판독기로 다시 읽어 배치 집합이 유지 집합과 정확히 같아야 하며(과잉·누락 모두 `readback_mismatch`; 에미터도 고리 닫힘 위나 단일 아닌 결합 위 표시는 거절) 센터·그룹 비교는 그대로다. canonical은 계속 입체를 쓰지 않고 동의를 요구한다. 읽기→저장→쓰기→읽기가 P29c2a RDKit 목록의 수락 고정 사례 전부에서 같은 배치를 낸다(Rust 시험이 저장 표를 직접 비교). 구분: 기호 규칙·`Mark` 표는 OpenSMILES에서, 그 밖의 배치·탐욕·누락 규칙은 Chemifree 규칙이며 CONTRACT '쓰기' 절이 구분해 적었다. 검증: `providers/tests/smiles_double_bond_write.rs`(손으로 푼 기대 텍스트·누락 종류·결정성), `double_bonds.rs`·`writer.rs` 단위 시험(`write_fault`, 일부러 틀린 배치 3종과 고리 닫힘 표시가 `readback_mismatch`), `application/tests/smiles_stereo_import.rs`, 적합성 `smiles-directional-bond-write-recorded`·`smiles-directional-bond-write-omissions`(suite_version 33), `scripts/verify-smiles-stereo-rdkit.py`(수동: 내보낸 텍스트를 RDKit이 읽어 3D 이면각으로 cis/trans를 저장 관계와, 이소머릭 SMILES를 입력과 비교, 쓰기 전용 5건; 비교하지 못한 사례는 실패). 아직 없다: canonical의 `/`·`\`, 8원자 미만 고리·누적 끝·방향족 끝의 쓰기, 입체성 판정. 수동 대조(RDKit 2026.09.1, `python -I scripts/verify-smiles-stereo-rdkit.py <chemifree>`, 3.13 임시 가상환경): 요약 줄 `75 fixtures, 48 double-bond geometry comparisons, 52 exports compared with isomeric SMILES, 53 exported double-bond geometry comparisons, 5 write cases, 0 failures`(종료 0). 일부러 망가뜨린 빌드(`emit.rs`의 기호 뒤집기와 읽기 검증 끝)로는 쓰기 사례 3건이 `FAIL`이고 `3 failures`, 종료 1로 대조가 실패할 수 있음을 확인했다(일반 고정 사례는 첫 표시가 임의라서 모든 기호를 같이 뒤집으면 같은 분자이므로 이 뒤집기로는 걸리지 않는다. 그 경우는 `smiles_double_bond_write.rs`가 잡는다). 변이 검사(기호 뒤집기·고리 닫힘 제외·미설정 이중결합 보호·고리 크기·읽기 검증 끝) 다섯 가지는 각각 시험을 실패시켰다.
- P12는 문서별 결합 길이·선폭·문자 스타일·탄소 라벨·표시 단위를 Undo/Redo와 저장에 포함하고, 전역 테마와 새 문서 기본 스타일은 데이터 디렉터리의 별도 `preferences.json`에 둔다. 새 문서는 생성 시 기본값 위에 환경 설정을 복사하며 기존 문서는 변하지 않는다. 초기화·다른 문서 스타일 가져오기는 선택 snapshot을 포함한 원자적 편집이다. 환경 설정으로 현재 스타일을 복사할 때는 앞선 문서 편집과 뒤따른 환경 설정 편집의 순서를 지킨다. 최초 환경 설정 읽기에 실패하면 Preferences의 재시도로 다시 읽고 저장된 테마를 적용한다. P12 당시 NMR·수치 계산 환경 설정은 미구현이었다. 현재 일반 NMR·수치 설정은 여전히 거절하고, P19의 질량 표시 자릿수는 별도로 저장한다. 형식 version 5는 스타일을 문서·이력에 저장하고 version 1–4를 기본 스타일로 메모리 이전한다. version 6은 결합 입체 표시(mark)와 명시된 입체 배치(stereo)의 저장 모델을 더한다(도메인·파일 형식에 더해 문서 snapshot의 `bonds[].mark`와 `stereo`로 HTTP·CLI·웹이 표시하고, `set_bond_mark`·`set_atom_configuration`·`set_bond_configuration`이 설정·해제한다. 유도·그리기·CIP·그룹·형식 입출력은 아직 없고 화학적 입체는 여전히 미구현이다. 입체가 있는 도면은 `chem.identity`·`chem.substructure`가 `partial`과 `stereo` 손실로 답하고, SMILES 내보내기는 `stereo_marks`·`stereo_configuration` 손실에 동의를 요구하며, MOL 내보내기는 P28b1 이전에는 `unsupported_stereo`로 통째로 거절했으나 P28b1부터는 표시를 쓰고 파일이 담지 못하는 입체만 동의를 요구한다. 이중결합 기준 이웃은 sp2 끝의 상보 위치로 정규화한다. CONTRACT.md의 Documents·MOL·SMILES·Graph identity·Substructure 절을 따른다). version 4의 장면·참조·선택·이력은 보존하고 이전 문서 덮어쓰기 및 이전 초안 복구 전 원본 바이트를 보관한다. 결합 획과 라벨이 겹칠 공간도 없는 경우 획은 생략하지만 결합은 선택할 수 있다.
- P29e(CDXML·CDX 제한된 도면 내보내기, P29는 `in_progress` 유지): HTTP·CLI의 `document.export { format: "cdxml" | "cdx", document_id, accepted_losses? }`가 첫 분자 배치의 한 페이지·fragment를 쓰고 `content`와 캡처한 문서/session `snapshot`을 돌려준다. 기존 rich `document`·`original` 경로와 입력을 섞으면 거절한다. 도면과 이력은 바꾸지 않는다. 확인된 typed carrier 네 개는 결합 `BondDisplay`(`Display`, `0601`, INT16 0–14), 원자 `EnhancedStereoType`(`0446`, UINT8 0–4), `EnhancedStereoGroupNum`(`0447`, 바이너리 UINT16, 공통 모델/CDXML int32), `ShowAtomEnhancedStereo`(`0445`, 1바이트 boolean/CDXML yes·no)다. 확인 안 된 이름·namespace·객체 위치·너비·값은 opaque로 유지하며 기존 변경·폐기 안전성 규칙을 풀지 않는다. 쐐기·해시의 뾰족한 끝, 단일 물결·이중 crossed를 쓰고, 표시·CIP·Geometry·BondOrdering를 지어내지 않는다. 저장 배치가 실제 출력 좌표(CDX 양자화 포함)·표시에서 유도한 것과 다르면 `stereo_configuration`, 저장 이중결합 배치는 `double_bond_configuration` 손실이다. 그룹은 모든 구성원이 출력에서 저장된 사면체 배치로 유도될 때만 쓰며 한 명이라도 안 되면 전체를 `stereo_group` 손실로 빼고 부분 그룹을 만들지 않는다. 위 손실과 원래 그룹 밖 저장 중심(`stereo_ungrouped_centers`)은 `loss_consent_required`의 `details.losses`·`loss_digest`를 보고 `accepted_losses`로 동의해야 내용을 준다(`consent` 키는 와이어에 없음; 출력이 바뀌면 동의도 바뀜). 번호 1–127을 유지하고 다른 번호(없음·0·음수·큰 수)는 종류별 가장 작은 빈 양수로 정규화해 알린다. 기존 유효 번호를 먼저 예약하며 번호가 다 차면 거절한다. 그룹 ID·추가 배치·장면·설정 등 미보존 항목도 보고한다. 도면에는 향상 입체 표시의 가시성 설정이 없으므로, 출력 그룹 구성원의 `ShowAtomEnhancedStereo=yes`(`0445=true`)는 보존이 아니라 명시적 내보내기 선택이다. 그룹을 하나 이상 쓰면 `enhanced_stereo_display` 손실을 정확히 한 번(`normalized`·`rendering`·동의 불필요) 보고하며, 그룹을 쓰지 않으면 이 플래그와 손실 모두 없다. 배치·그룹 왕복 비교는 도면이 저장하지 않는 이 가시성 설정을 제외한다. 웹 내보내기 UI, 이중결합 E/Z 유도, 전체 형식 호환은 후속이다. 이번 격리 검사 통과: 도면 export 연산 7개, stereo import 연산 34개, typed carrier 제공자 5개, application 단위 25개. 전체 릴리스·P29 완료 또는 최종 검증 완료 선언이 아니다.

- P29f(CDXML·CDX 도면 내보내기 웹 연결; bounded P29 완료 근거는 아래 P29g): `apps/web/src/components/interchange-export-panel.tsx`의 **CDXML and CDX export** 패널이 `Preview CDXML export`·`Preview CDX export`로 같은 P29e 연산을 호출한다. 손실을 보여 주고 필수 손실은 `Accept these losses and preview CDXML`·`CDX`로 명시적으로 수락한 뒤에만 다운로드를 제공한다. 유효한 다이제스트가 없는 동의 제안으로는 쓸 수 없고 다이제스트가 바뀌면 다시 검토한다. 미리보기·동의 제안·재시도·다운로드는 전체 변환 snapshot과 service generation에 묶이며 ID·revision 일치만으로 승인하지 않는다. 편집·다른 문서·다른 형식·감지된 재시작은 옛 결과를 무효화한다. 내려받기 직전 같은 형식·동의로 다시 내보내고 snapshot·내용·손실이 모두 같아야 파일을 만든다. CDXML은 UTF-8, CDX는 전송용 base64를 해독한 바이너리로 `chemifree.cdxml`·`chemifree.cdx`를 내려받는다. 첫 배치만, 실제 출력 그림에서 유도되는 전체 그룹만, 표시·CIP를 지어내지 않음 등 P29e 의미·한도를 넓히지 않는다. 그룹 전체 누락·그룹 식별자 누락·그룹 밖 중심의 해석 불확실성을 서로 다른 문장으로 알린다. `document-contract.ts`의 요청·응답 검증과 hook의 현재 도면/세대 검사가 같은 경계를 지킨다. `scripts/web-interchange-export-check.mjs`를 포함한 P29f npm run check와 browser smoke는 통과했고 Codex·독립 subagent 리뷰 두 건을 완료했다. 전체 출시 완료를 뜻하지 않는다. P29e 검증 및 후속 리뷰 수정 기록은 별도로 유지한다.

- P29g(형식별 bounded 입체 보존 근거 정리, 문서화된 제한 프로필의 P29 `done`): `docs/CONTRACT.md`의 `Stereo interchange evidence (P29g)` 표가 CDXML·CDX·기록형/canonical SMILES·V2000·V3000의 지원·정규화·동의·거절과 증거를 나란히 적는다. conformance suite 25는 99/99 통과(accept 74, reject 25): CDXML·CDX 그룹/번호 정규화 왕복 두 사례와 정확한 손실 동의·전체 그룹 누락 한 사례를 더했다. `stereo_codec_corpus` 두 테스트도 통과했다. 기존 독립 corpus 23개 × 입력 코덱 2 × 출력 코덱 2 = 92개 왕복 경로, 공개 두 중심 도면에 별도로 선언한 그룹 partition 4개 × 코덱 경로 4 = 16개이며 그래프·배치·그룹·표시를 따로 대조한다. 기존 23개 corpus는 바꾸지 않았고 새 partition을 공급자/원본 그룹 데이터로 주장하지 않는다. `0445`는 가시성 보존이 아니다: 도면에는 가시성 설정이 없어 출력 그룹이 있으면 `ShowAtomEnhancedStereo=yes`/`0445=true`로 명시 선택하고 `enhanced_stereo_display` 정규화를 한 번 보고하며 그룹이 없으면 둘 다 없다. 배치·그룹 왕복에서 가시성은 제외한다. 별도 네트워크 없는 RDKit 2022.03.2 대조는 도면 23개 0 problems, SMILES 24개 0 failures, 지원 V3000 core·marks·group partition 일치였다. 단 RDKit이 `STERAC-128` collection을 건너뛰므로 그 음수 번호의 외부 검증을 주장하지 않는다. CDXML·CDX 출력 자체를 RDKit이 독립 판독한 것은 아니다. SMILES 방향 결합 `/`·`\`는 열린 P21에 연결한 **P29c2**라는 미구현 후속 범위이며 `directional_bond_unsupported`로 거절한다. 고립 전자쌍을 넷째 자리로 갖는 SMILES 표는 계속 거절하고 저장된 해당 배치를 기록형으로 빼려면 손실 동의가 필요하다. 전체 호환·출시 완료 선언은 하지 않는다.

- P31(제한된 웹 viewport 완료, [#150](https://github.com/EunhakChoi/chemifree/pull/150), 병합 `7fb7ae99a5dff9c8e70f16f0aecdd3f6e1ab1258`; [병합 main CI](https://github.com/EunhakChoi/chemifree/actions/runs/42084338264)의 check·browser 통과): 문서 좌표와 브라우저 탭의 캔버스 중심·배율을 분리했다(`editor/viewport.ts`, `hooks/use-canvas-viewport.ts`). 배율은 문서 point당 CSS px이며 1/4096–32로 제한한다. 처음 열기·문서 ID 변경·Fit drawing은 기존 `geometry.viewBox`(빈 400×240 frame, 레이블·배치 frame·그래픽·표시 중인 그룹 레이블 포함)에 맞춘다. 편집·가져오기·Undo/Redo·ResizeObserver 크기 변경은 현재 중심·배율을 유지하고 자동으로 다시 맞추지 않는다. 크기 0이면 첫 fit을 양수 크기까지 기다리며 비유한·특이 screen transform은 편집 좌표를 만들지 않는다. 상태는 저장·복구·환경 설정·HTTP/CLI에 들어가지 않고 모델 명령·revision·dirty·Undo를 만들지 않으며 문서 전환·새로고침 때 사라진다. 툴바 Zoom in/out·Fit drawing·Reset zoom (100%)와 Pan view(H), Ctrl/⌘+wheel의 포인터 고정 확대, 가운데 버튼·Space+드래그·Pan view 한 포인터 이동이 있다. 캔버스 포커스에서 +/=·− 확대/축소, F fit, 0 배율 1(중심 유지), 화살표 40 CSS px 이동이며 입력란·대화상자의 키는 가로채지 않는다. 터치는 Pan view 한 포인터와 툴바만 지원하고 pinch·다중 터치·회전·관성 이동은 없다. 클릭/드래그 문턱은 3 CSS px, 원자·결합 hit 여유는 명목 9/5 CSS px(레이블·짧은 결합 보정 유지), 실제 편집은 역 SVG 변환과 기존 0.01 point 반올림이다. Escape·blur·cancel·capture 상실은 미확정 preview를 커밋하지 않는다. 격리된 최종 로컬 검증에서 client 351개, conformance 99개, traceability·checker 42개와 브라우저 스모크가 통과했다. 독립 리뷰 2건과 Codex 리뷰 1건의 지적을 수정했고 최종 Codex 요약은 미해결 지적 없음이다. 샌드박스 밖의 짧은 data-page 진단은 제한 환경 검증으로 세지 않는다. 정확한 범위와 실행 기록은 [P31 완료 기록](verification/p31-viewport-completion.md)을 따른다.

- P14의 선택형 외부 DATA registry와 typed reader 구현은 완료됐다. 공개 ManifestV1의 정규화·원문 해시를 분리하고 신뢰된 개인용 검토·root·파일 식별자를 검사한 뒤 스물아홉 선택 데이터 역할을 불변 타입 값으로 읽는다. phase 6의 열한 프로필과 phase 4의 열세 프로필은 고정된 registry·형식·manifest 파일 바이트와 필수 파일 집합과 제공된 선택 파일을 검사한다. 명명 label의 종류·하위 종류, 원문 바이트와 반복 표기는 독립적으로 보존한다. NMR 데이터에서는 feature schema의 파일 해시와 항목·선언된 출처 범위를 검증하고 큰 정수와 정수인 소수·지수 표기를 정확히 보존한다. 출처 원본 파일 자체를 열거나 검증하지 않는다. 질량 입력은 원문 십진수와 binary64 참고 비트, 원소·동위원소·선택·별칭 및 정확한 큰 비영 출처 범위를 검증한다. 제공된 원문은 실제 바이트와 줄 해시도 검사한다. P14 당시 NMR·질량 계산과 feature-schema 모델 바인딩은 미구현이었다. 현재 P19가 검증된 질량 입력을 소비하며 NMR과 feature-schema 모델 바인딩은 미구현이다. 질량의 #41·#42는 리뷰 3회 한도에 따라 미병합 종료했고 이번 구현은 최신 main에서 독립적으로 다시 작성했다. 회차별 근거는 `docs/verification/review-history-batch2.md`에 있다. 명명 query·retained 패턴의 별도 predicate 선언과 XLogP 100행의 큰 family 인덱스·binary64 비트·원시 수치를 보존하지만 매칭·예측 바인딩은 미구현이다. 명명 lexicon과 두 치환 표의 바이트·순서·그래프 참조를 보존하지만 명명 문법과 모델 바인딩은 미구현이다. nickname XML의 ID·원자/결합 참조와 alphabet 후보를 보존하지만 전체 CDXML 참조 검증이나 생체고분자 확장은 미구현이다. 원문 XML의 사용자 정의 엔터티 선언은 미지원으로 거절한다. prediction 11개 파일은 유한 비트·회귀 순서·feature 해시와 출처 범위를 검사하되 전체 메타데이터의 테이블 대응 및 예측 엔진은 미구현이다. phase 4 NMR carrier의 19개 정규화 스트림과 선택적 원문을 검증하고 선언된 큰 줄 번호를 보존하지만 NMR 엔진은 미구현이다. 독립 AqSolDB CSV의 9,982행과 추가 열을 보존하고 추가 열 개수만 보고한다. 독립 NIST snapshot의 부호 있는 큰 출처·동위원소 필드와 중복 키가 없는 불투명 합계를 보존하며 현재 P19는 선택된 snapshot에 한정된 계산 정책을 적용한다. CLogP carrier의 11,987행과 원시 비트·텍스트를 보존하지만 fragment 매칭과 예측은 미구현이다. 경험 입력의 44,202행과 F32 원시 비트·십진 표기를 보존하지만 단위·그래프 매칭과 예측은 미구현이다. HELM·템플릿·명명·CMR reader는 정수인 소수·지수 입력도 정확히 읽으며, HELM ID와 템플릿·명명의 큰 생산자 숫자 및 CMR 원문 숫자를 보존한다. 독립 HELM 레코드 705개의 null·선택 필드와 철자를 보존하지만 attachment·입체·결합 규칙은 미검증이다. phase 4 템플릿 프레이밍의 20,467행을 읽지만 활성 템플릿 연결이나 생체고분자 확장은 미구현이다. phase 4 명명 자료의 텍스트·순번·생산자 파싱 보고를 보존하지만 행 사이 대응과 독립 화학 파싱은 검증하지 않는다. CMR 배열은 원시 바이트·0 기반 위치와 정확한 JSON 숫자 표기를 보존하며 미확정 수치 비트 형식이나 CMR 엔진을 추론하지 않는다. phase 4 메타데이터·binary64 literal·Real48 표를 타입으로 보존하지만 Real48 원문과 유리수의 상호 검증이나 수치 연산은 미구현이다. 윤곽 두 역할은 별도 호스트 선택과 공개 metadata 해시를 확인하고 binary64 원시 비트를 보존한다. 공개 registry 해시만으로 manifest 소속을 증명하지 않는다. HTTP·CLI·웹은 데이터 상태를 표시하고 데이터가 없어도 편집할 수 있다. 신뢰된 host가 개별 등록을 선택하며, 집계 registry 해시만으로 특정 manifest의 소속을 증명하지 않는다. 실제 개인 DATA와 의존 모델은 검증하지 않았으며 데이터 로딩은 화학 엔진이 아니다. 정확한 선택 방법과 한계는 [DATA.ko.md](DATA.ko.md)에 있다.
- P14의 manifest에 선택 원문 파일이 포함돼 있어도 그 파일이 없으면 정규화 자료를 읽을 수 있다. 필수 파일의 누락과 존재하는 선택 파일의 손상·접근 오류는 계속 거절한다.
- P14의 공통 U64와 phase 6 원소 기호·타입 원소·명명 순위 reader는 정수값인 소수·지수 표기를 원문에서 정확히 읽는다. 명명 label·query·retained pattern·lexicon과 nickname의 출처 인덱스도 최대 4096자리까지 정확히 보존한다. 선택 원본과 범위의 대응이 공개 계약에 명시되고 원본이 제공된 경우에만 실제 범위를 대조한다. 예측·질량과 phase 4 CLogP·경험 자료도 불활성 출처 정수를 최대 4096자리까지 정확히 보존하며, 실제 배열 참조와 명시된 정수 폭은 별도로 제한한다. phase 7 명명 reader에는 명세의 별도 정수 토큰 규칙을 유지한다.
- P15의 수치 기반 범위는 완료됐다. `chemifree-numerics`는 부호 있는 정확한 유리수와 Real48·binary32·binary64·80비트 확장 형식의 원시 저장 비트 사이를 명시된 반올림으로 변환한다. 유한 사칙연산의 중간 저장은 호출자가 형식을 선택하고, 비유한 값·지원하지 않는 부호화·0 제수·오버플로는 오류로 다룬다. 선택된 각도 계산은 확장 중간 연산의 순서와 binary64 저장을 지키며 불규칙도는 반쪽을 위로 반올림한다. 컴퓨터 point 등 길이 단위와 명시적 양수 몰질량을 쓰는 Real48 mol/L–g/L 변환은 독립 물리 정책으로 제공한다. 6자리 기본·0–8자리 고정 문자열과 정확한 유리수의 3자리 반올림 후 F32 저장은 서로 다른 정책이다. 다른 화학 단위·레거시 상수와 화학 결과 UI는 아직 미구현이다. 일반 계산 정밀도는 계속 `not_implemented`이고 P19는 질량 표시 자릿수만 별도로 저장해 새 결과에 적용한다. 경계와 독립 기준은 [NUMERICS.ko.md](NUMERICS.ko.md)에 있다.
- 이후 문서나 코드가 변경될 수 있으므로 작업 시작 시 git status, git log와 현재 CI를 다시 확인한다. 기존 사용자 변경은 보존한다.

## P35k 전달

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

문서 `label_style: normal|italic`을 추가했다(기본 normal). 기존 400/500 또는 bold 700과 조합하고 화학 라벨 텍스트에만 적용한다. radical/attachment와 독립 caption은 그대로다. API/CLI/설정/환경 설정/복사/undo/replay/저장 복구가 같은 값을 전달한다. native v19는 current/history 필드를 엄격히 검사하고 v1–18을 normal로 읽으며 예전 바이트를 보존한다. SVG italic 실측은 문서와 viewport/font provenance를 따른다. P35는 in_progress이며 `docs/verification/p35k-label-style.md`의 점검은 작성만 했고 실행하지 않았다.

## 먼저 읽을 파일

1. 프로젝트 루트의 AGENTS.md.
2. 이 문서와 ../README.md.
3. CONTRACT.md: 현재 v1 계약(문서 API·명령·오류·쓰기 보호·파일 형식)과 버전 정책.
4. SHADCN_REVIEW.ko.md: UI 도구 선택, 현재 연결 상태와 정책 제안.
5. TRACEABILITY.ko.md: 요구사항·공개 선언 추적, conformance runner와 추적 검사가 확인하는 것과 확인하지 않는 것.
6. testing-practice.md: 테스트 방법(실패 확인, 결정성, 독립 oracle, 격리 실행)과 검증 명령 목록.
7. roadmap/implementation-roadmap.json(.html): PR 계획과 행별 상태, 그리고 실행 순서(`tracks`). 후속 계획 ID는 이 행들이다.
8. ARCHITECTURE.md: 현재 코드 구조(크레이트·포트·연산 표면·잠금·문서 모델·렌더링)와 2026-11-10 구조 재검토의 결정·계획·미룬 항목.
9. verification/review-history.md, verification/review-history-batch2.md: PR별 리뷰 회차·CI 이력과 정정. 닫힌 PR의 지적은 이후 설계 요건이다.
10. architecture.html: scaffold 기준의 레이어·소스 링크를 담은 대화형 설계안(스냅숏). 브라우저로 열 수 있다. 현재 구조는 ARCHITECTURE.md를 본다.
11. 같은 PC에서 존재한다면 private/SESSION_CONTEXT.ko.md: 승인된 공개 기능 명세의 로컬 경로와 기존 사용자 결정만 담은 보조 인계. Git에 포함하지 않는다.

## 완료한 기반

| 영역 | 실제 상태 |
| --- | --- |
| apps/web | React/TypeScript/Vite. 런타임·capability 카드와 문서 편집기: 새 문서·목록(제목 검색, 제목·최근 저장 순 정렬, 이름 변경, 휴지통으로 이동 확인, 휴지통 복원)·열기, SVG 구조 캔버스(src/editor), 도구(선택·원자·결합·지우개), 원소·결합 차수, 인스펙터(원소·query·전하·동위원소·수소·라디칼·attachment point·결합 종류, 최신 문서 기준 편집), Undo/Redo·저장·닫기(미저장 확인), 단축키, 충돌·저장 실패 안내, 파일·복구 초안 상태 표시와 자동 저장(재시도), 복구·초안 버리기·사본으로 복구 배너, 사본으로 저장(대화상자·편집 대상 안내), 입체 표시 그리기(쐐기·해시 쐐기·물결 결합 도구 변형, 인스펙터 "Drawn mark" 행, 상태 줄) |
| apps/api | Axum loopback HTTP. 문서 생성·조회(목록 query·sort)·트랜잭션·undo/redo·저장·닫기·autosave·save-as·recover·recover-as-copy·discard-draft·rename·delete, 휴지통 목록·restore. Host/Origin/Sec-Fetch-Site 검사, 프로세스별 세션 토큰, JSON·256 KiB 제한, v1 오류 envelope |
| apps/cli | status/capabilities와 documents list(--query, --sort)·create·show·apply·undo·redo·save-as·recover·recover-as-copy·discard-draft·rename·delete·trash·restore. 같은 Application을 HTTP 없이 호출, 편집마다 저장 |
| crates/domain | 원소(1–118), 기록 상태(원소/query 원자, 수소, 라디칼, attachment point, 결합 종류·query 결합)와 조합 규칙, 화학 그래프(분자 m1)와 장면(페이지 p1, 분자 장면 인스턴스 s1…·인스턴스별 원자 위치) 분리, 안정 ID·참조 불변식, 입체 표시·배치 저장 모델(crates/domain/src/stereo.rs: 결합 mark, 사면체 중심·이중결합 상태, 이중결합 끝의 수소·고립 전자쌍 기준을 상보 위치로 정규화, 이웃 변경 시 자동 삭제와 그 목록 `Applied.cleared`, `add_atom.bond_to`가 만든 결합을 뒤 명령이 `$N`으로 가리키는 `Created::AtomAndBond`; CIP·유도는 미구현), 명령, 원자적 트랜잭션, 그래프·장면을 한 단계로 되돌리는 change-set Undo/Redo, 저장본 복원 검증, 독립 사본(copy_as). 외부 의존성 없음 |
| crates/application | 세션(작업 사본), expected_revision 충돌, request_id 재전송, 실행 중인 request_id는 다른 잠금 없이 즉시 request_in_progress, 문서별 차례(최대 3초 대기 후 busy), 저장 실패 사유(read_only/busy/io), 저장 커밋 후 ACK, 자동 저장·복구(번호 일관성)·사본, 목록 검색·정렬, 이름 변경·휴지통 이동·복원(같은 차례·request_in_progress 규칙), 공유 DTO, DocumentRepository(초안 소유 계약 포함)·CapabilityCatalog port |
| crates/conformance | conformance runner(lib)와 `chemifree-conformance`. conformance/cases의 사례를 공유 Application에 HTTP 핸들러와 같은 요청 타입·인자로 호출하고(HTTP 계층과 상태 코드는 다루지 않음, 사례마다 새 임시 데이터 디렉터리, `restart`는 정상 종료 없는 재시작), passed·failed·not_run을 kind별로 따로 기록한다. 기록은 docs/verification/conformance-report.json |
| 추적 | docs/traceability/requirements.json(요구사항 33개의 부분별 상태·구현 경로·근거·후속 계획), declarations.json(공개 선언 2,914개의 경로별 수), scripts/traceability-check.mjs. 규칙과 한계는 TRACEABILITY.ko.md |
| crates/providers | 로컬 JSON 파일 저장소(형식 version 7, 압축 JSON, version 1–6 문서·초안 읽기 시 이전과 문서 덮어쓰기·초안 복구 전 원본 migrated/ 보관, 임시 파일 → fsync → rename(커밋 시점) → 가능한 경우 디렉터리 sync, base revision 검사, 손상 파일 거절), 별도의 환경 설정 저장소와 잠금, 문서별 OS 저장 잠금(locks/), 복구 초안(drafts/, 소유 잠금, 커밋 중 초안 정리), 휴지통(trash/, 저장 잠금·초안 소유 잠금 아래 rename 한 번으로 이동·복원, 권한 거절은 Denied), capability 목록 |
| 개발 환경 | npm/Cargo workspaces, lockfiles, npm run dev/check, test:contracts, test:browser, GitHub Actions(check·browser job) |

의존 방향은 Application → Domain, Providers → Application + Domain이다. API와 CLI가 가장 바깥에서 Application과 concrete provider를 조립한다.

HTTP 계약은 health·capabilities·session과 /api/v1/documents 아래 생성·조회·transactions·undo·redo·save·close·autosave·save-as·recover·recover-as-copy·discard-draft다. CLI는 status·capabilities·documents 하위 명령으로 같은 Application을 호출한다. 모든 JSON에는 api_version: v1이 있다. 세부 내용은 CONTRACT.md에 있다.

runtime_inspection, document_editing, structure_analysis(Valence inspection으로 범위가 지정된 검사), format_conversion(MOL/SDF V2000·V3000, CDXML과 CDX의 명시된 부분), persistence가 available이다. 연산별 실행 여부는 operation_catalog가 기준이다. local_model_loading, authentication, windows_bridge는 not_implemented다.

## UI 결정

- 웹 우선이며 데스크톱 셸은 선택적 후속 확장이다.
- shadcn/ui의 공식 @shadcn registry, Base UI/Nova를 적용했다.
- 설치 컴포넌트: Alert, Alert Dialog, Badge, Button, Card, Empty, Field(Label, Separator), Input, Kbd, Skeleton, Spinner, Toggle Group(Toggle), Tooltip. 기존 button.tsx는 notice 헤더만 달라 덮어쓰지 않았다.
- 과학 렌더러는 apps/web/src/editor에 두고 일반 UI 컨트롤과 분리했다.
- 일반 UI는 semantic token과 variant를 사용한다. 과학 SVG/Canvas renderer는 별도 제품 모듈로 둔다.
- @shadcn/lint는 ESLint plugin으로 등록되어 있지만 기본/CI 디자인 규칙은 0개다. 등록 사실을 디자인 정책 강제 적용으로 설명하지 않는다.
- 임시 stdin probe에서 no-raw-colors와 no-restyle 탐지를 확인했다. 그 probe가 기본 설정을 변경하지는 않았다.
- Base UI의 내비게이션은 일반 anchor + buttonVariants를 사용한다. Button render anchor 패턴은 링크를 button 역할로 바꾸므로 재도입하지 않는다.

## 검증과 실행

Node 22.22.2, npm 11.13.0, Rust 1.95.0을 사용했다. 세부 의존성은 lockfiles를 기준으로 한다.

~~~bash
npm ci
npm run dev
# Web: http://127.0.0.1:5173
# API: http://127.0.0.1:3001

npm run check
cargo run --locked -p chemifree-cli -- capabilities --json
~~~

검증된 내용(첫 수직 기능과 저장·복구 보강):

- npm run check: lint, TypeScript, web client 검사(test:client), production build, rustfmt, clippy, Rust workspace 테스트, test:contracts, test:conformance, test:traceability, test:checks(추적 검사 주요 규칙의 node:test 42개). 각 실행의 테스트 수와 결과는 해당 실행 기록을 따른다.
- npm run test:conformance: conformance 사례를 실행해 target/conformance/report.json을 쓰고 실패가 있으면 종료 1. npm run conformance:record는 커밋할 기록을 다시 쓴다. npm run test:traceability는 추적 파일·로드맵·기록·npm 스크립트·집계 줄을 검사하고, CHEMIFREE_SPEC_DIR를 주면 명세의 해시·ID·연산 이름·선언 수와도 비교한다. 무엇을 확인하고 무엇을 확인하지 않는지는 TRACEABILITY.ko.md에 있다.
- npm run test:client: 웹 클라이언트(document-contract.ts)를 브라우저 없이 Node의 타입 제거 실행으로 불러 각본대로 답하는 서비스에 붙인다. 브라우저로는 순서를 맞출 수 없는 경우(응답을 잃은 생성·사본·저장을 다시 묻는 사이 다른 요청이 서비스 재시작을 발견)를 매번 재현한다. 재시작 뒤에는 옛 request_id를 새 프로세스에 보내지 않고 결과를 알 수 없다고 알리는지, 프록시(Vite)가 연결이 끊겨 돌려준 502를 '응답 없음'으로 다루는지, 세션 토큰 요청이 실패해도 어디로 보냈는지를 잊지 않는지, 다시 물어 받은 생성·사본 응답이 옛 기록일 수 있어 문서를 다시 읽는지, 그 다시 읽기가 실패해도 ID를 유지해 중복 생성하지 않는지, 초안 실패 기록(code·reason)을 읽고 알 수 없는 reason을 거절하는지, 초안 결과 다시 읽기가 읽기 전·응답 중의 서비스 재시작을 알리고 같은 프로세스면 문서를 돌려주는지, 재시작을 알아챈 뒤의 편집이 옛 토큰으로 거절되어 새 프로세스에 그대로 적용되지 않는지, 아직 쓰지 않은 페이지도 문서를 연 뒤의 재시작을 알아채는지, 재시작을 본 뒤 문서를 다시 읽으면 새 프로세스에 묶이는지 확인한다. capabilities 응답의 연산 카탈로그를 검증하고(이전 v1 응답처럼 없으면 null) 알 수 없는 실행 상태·표현·중복 연산을 거절하는지, 문서 응답의 molecule·scene을 받아들이고(없는 이전 응답도 허용) 위치가 빠지거나 남는 인스턴스·중복 인스턴스·다른 페이지/분자·첫 인스턴스와 다른 atoms[].position을 거절하는지, 새 원자의 인스턴스별 위치 정책(결합 상대 기준으로 옮겨 서로 결합한 새 원자와 기존 원자에 결합한 새 원자의 결합 길이·방향이 모든 인스턴스에서 같음, 결합 없는 첫 원자는 가장 가까운 원자의 차이만큼, 원자가 없으면 같은 점, 인스턴스 하나면 position), Duplicate placement가 마지막 인스턴스를 복사하는지, 배치 이동·삭제가 적용될 때의 최신 문서로 만들어지는지(삭제된 배치·마지막 배치는 보내지 않음), 카탈로그 기능 행의 `commands`(없는 이전 응답 허용, 목록이 아니거나 이름이 아니면 거절)와 인스턴스가 바뀐 뒤 대기 중인 제스처가 버려지는지도 본다. 기록 상태는 상태가 있는 응답·이전 응답(기본값 채움)을 받고 일부만 있거나 섞인 응답·범위 밖 값을 거절하는지, invalid_command의 reason을 읽는지, 라벨 배치(inferred 수소는 아무것도 더하지 않음, 상자가 라디칼 점·attachment 표시를 포함, 긴 query 목록 줄임과 전체 이름, 명시 수소의 쪽), 결합 자르기·좁을 때의 가운데 획, 결합 종류별 모양과 이름, 고리를 섞인 방향으로 그려도 aromatic 점선이 안쪽에 있고 꼭짓점에서 교차하지 않음, 치환기 둘 사이의 고리 결합(ortho)과 융합 고리(나프탈렌 꼴)를 양방향으로 그려도 안쪽, 고리를 한 번 찾아 모든 배치에 씀, 기호 앞뒤 글자가 한 텍스트로 이어지고 기호 예약 폭이 원자 중심, 기호 예약 폭과 측정한 자연 폭(I·Cl·W), 같은 상태의 원자가 라벨 배치를 공유함, 라벨 상자와 배치 테두리·ID로 커지는 보기 상자, 반지름 9pt와 라벨 상자로 하는 적중 판정(O·N의 ±6·±8pt), 배치가 붙는 접근성 이름, 끌기 경로마다 결합이 시작점에서 시작함(dative 반대 방향 결합 교체 포함), 최신 문서로 만드는 인스펙터 편집(전하→query, query→전하, 목록→not, not→목록 순서 모두 유지)을 확인한다(node:test 146개(이번 실행에서 실패 0)). 같은 문서의 초안이 바뀌어도 사본 복구 요청 키는 같으므로, 한 프로세스에서 같은 문서의 다른 초안을 연달아 사본 복구하면 이전 응답이 재생될 수 있다(두 프로세스가 한 데이터 디렉터리를 쓸 때만 가능).
- npm run test:contracts: 실제 API·CLI 프로세스와 임시 데이터 디렉터리. HTTP = CLI JSON, 쓰기 보호, 생성→편집→undo/redo→저장→닫기→다시 열기, request_id 재전송·재사용 거절, revision/save 충돌, 저장 실패 후 재시도, API 강제 종료 후 마지막 커밋 복구. 같은 기준에서 동시에 저장하는 CLI 6개(정확히 하나만 커밋), 잠금을 쥔 채 강제 종료된 프로세스 뒤의 저장, API와 CLI의 저장 경쟁, 자동 저장 → SIGKILL → 재시작 → 복구(내용·Undo/Redo·ID·리비전), 초안 버리기와 재시작 후 미재출현, 오래된 초안의 사본 복구, 손상 초안, 자동 저장 실패·재시도, HTTP·CLI 사본 저장과 독립성, 사본 저장 실패 후 원본 보존·재시도, 원본 초안을 지울 수 없을 때(drafts/ 권한 오류) 사본은 커밋되고 원본 세션·초안이 그대로 남으며 응답이 closed: false로 알리는지. 저장 피드백: API의 저장이 잠금 안에서 멈춘 동안 같은 request_id로 다시 물으면 즉시 request_in_progress, 그 뒤에 줄 선 요청(저장·자동 저장·사본)은 3초 뒤, 같은 문서를 저장하려는 CLI는 5초 뒤 busy로 거절되고 아무것도 바뀌지 않음, 끝난 뒤 다시 물으면 다시 쓰지 않고 커밋 결과를 돌려줌, 읽기 전용 documents/는 reason read_only. 잠금 보유 여부는 sleep이 아니라 flock 비차단 시도로 확인한다. 경쟁 재현에는 debug 빌드 전용 CHEMIFREE_TEST_COMMIT_DELAY_MS(저장 잠금 안 대기)를 쓴다. 잠금을 끈 빌드에서는 6개가 모두 커밋되어 이 검사가 실패함을 확인했다. 데이터 디렉터리에 둔 version 1 파일을 HTTP와 CLI로 열어 같은 응답·s1 위치·이력을 확인하고(읽기는 파일을 바꾸지 않음), HTTP undo·저장과 CLI redo 커밋이 각각 원래 바이트를 migrated/<id>.v1.json에 남기며 다음 저장이 그것을 덮어쓰지 않는지, version 1–5를 읽고 미래 version 6은 unreadable로 거절하며 그대로 두는지 본다.
- npm run test:browser(로컬, CI browser job에서도 실행): Chrome으로 편집 흐름 전체, 키보드 단축키, 미저장 닫기 확인, 충돌 Reload, 낡은 화면에서 확인한 변경 버리기 거절, 저장 실패·재시도, 읽기 전용 저장소와 CLI가 잠금을 쥔 문서의 안내('Storage is read-only', 'Document busy'), 페이지 제한(10초)보다 늦게 온 저장 응답을 같은 request_id로 다시 물어 '저장됨'으로 확인(한 번만 커밋), 응답이 두 번 끊긴 저장의 'Save not confirmed'와 Check again, 사본 요청이 진행 중일 때 같은 ID로 다시 물어 사본 하나만 생성, CLI와의 저장 충돌, 요청 처리 중 반복 입력(원자 겹침 방지·전하 클릭 누락 방지), 잘못된 동위원소 입력 거절, 거절된 편집 오류가 뒤이은 성공에 지워지지 않음, 응답을 잃은 문서 생성의 재시도(중복 생성 없음), 그 사이 API가 재시작되면 재전송하지 않고 목록 확인 안내, 자동 저장 상태, API 강제 종료 후 Reload → 복구(그림·Undo 이력), 초안 버리기(확인 대화상자), 오래된 초안의 사본 복구와 원본 열기, 자동 저장 실패·Retry now, 편집이 계속되어도 밀리지 않는 재시도, 서비스의 초안 실패 기록 표시(사용자 조치 포함)와 서비스 혼자 하는 재시도(페이지 초안 요청 0회), 기록 첫 읽기가 실패해도 페이지가 옆에서 다시 쓰지 않음, 결과 읽기가 실패하면 다시 읽음, 다른 문서로 옮기면 실패가 보이지 않고 떠난 문서를 읽지 않음, 실패 중 API 재시작 때(아직 쓰지 않고 문서만 연 새 페이지에서도) 새 프로세스의 저장본 대신 '중지'와 그림 유지(API가 다시 뜰 때까지 문서 읽기를 route로 붙잡아 프록시 502를 피함), 기록 필드가 없는 서비스에서는 페이지가 직접 재시도, 재시작 뒤 새 서비스 기준의 초안 상태(이전 초안이 있으면 '일시정지', 버린 뒤 다시 초안 작성), 사본으로 저장(원본 파일 불변), 다른 문서로 넘어간 뒤 도착한 자동 저장 응답 무시, 문서를 떠나기 전 대기 중인 작업의 초안 작성, 다른 클라이언트가 세션을 앞서 나가도 자동 저장이 1초마다 반복되지 않음, 원본 초안을 지울 수 없어(drafts/ 읽기 전용) 원본이 미저장 변경과 함께 남은 사본 저장의 안내·원본 열기, 사본으로 돌아왔을 때와 서비스 재시작 뒤 지난 안내가 사라지는지, Duplicate placement로 만든 두 번째 배치를 이동 버튼으로 옮겨도 그래프와 첫 배치가 그대로인지·두 배치에 함께 놓이는 새 원자·한 배치에서만 움직이는 원자 끌기와 Undo, 다시 Duplicate하면 마지막 배치(옮긴 두 번째 배치)를 복사해 겹치지 않는지, 인스펙터로 결합 탄소에 명시 수소 3개·doublet 라디칼, 다른 결합 탄소에 attachment point 1, 결합에 aromatic을 주고 고립 질소는 inferred(개수 없이 N)로 둔 그림을 좁고 넓은 기호(I, 전하를 준 Cl)와 명시 수소를 준 긴 query 목록 원자를 더해, 모든 배치에서 렌더된 SVG로 재어 강제 길이(textLength)로 그린 글자가 없고 기호와 앞뒤 글자(H3C, Cl+, query의 H2) 사이가 2pt 이내이며 그려진 글자·표시가 모두 캔버스가 예약한 라벨 상자(data-box) 안이며 그 상자 안에서 끝나는 결합 획이 없고 모든 라벨 상자·배치 테두리·배치 ID가 보기 상자 안인지, 저장·페이지 새로고침·닫고 다시 열기 뒤에도 같은지, 첫 `/transactions` 요청을 붙잡은 채 전하→query, query→전하, 목록 입력→not을 눌러도 거절되는 요청이 없고 둘 다 남는지, 320/390px, dark mode. 결과는 verification/editor-browser-smoke.json.
- 브라우저 검증 중 serde_json 기본 float 파서가 다시 열 때 1 ULP 오차(226.39999999999998 → 226.4)를 내는 버그를 발견했고 float_roundtrip 기능으로 수정, 회귀 테스트를 추가했다.

scaffold 시점 기록은 verification/의 기존 JSON에 남아 있다. 화학적 정확성 검증은 수행한 상태가 아니다.

이전 편집기 납품 당시의 무거운 로컬 검사는 자식 프로세스를 포함하는 단일 systemd 사용자 cgroup에서 직렬 실행했다. 최초 `MemoryMax=8G`에서 사용자 요청에 따라 `16G`로 변경했고 `MemorySwapMax=0`, Cargo 작업 2개·Rust 테스트 스레드 2개를 사용했다. 그 세션의 cgroup peak는 16,437,227,520바이트, OOM·OOM kill은 0이었다. 이번 배치는 공유 16GiB·swap 0 슬라이스와 직렬 잠금, worktree별 별도 Cargo target, Cargo 작업 1개·Rust 테스트 스레드 1개를 사용한다. scope는 세션 종료 후 달라질 수 있으므로 다음 세션은 실제 cgroup 한도를 다시 확인한다.

CI는 실행 중인 전역 npm을 교체하지 않는다. 별도 runner-temporary prefix에 npm을 설치하고 PATH에 추가하는 현재 방식을 유지한다.

## 알려진 한계

보장과 한계의 기준 목록은 CONTRACT.md의 "Guarantees and known limits"다. 리뷰와 변경은 그 목록에 맞춰 판단한다. 아래는 구현 관점의 보충이다.

- 작업 사본은 API 프로세스 메모리에 있다. 프로세스가 끝나면 마지막 커밋과 마지막 복구 초안이 남는다. 마지막 초안 이후의 편집(웹이 열려 있으면 보통 1–5초, 다른 클라이언트만 있으면 2–10초, 초안 쓰기가 실패·차단 중이면 더 길다)은 비정상 종료 시 사라진다.
- API 프로세스가 클라이언트 없이도 초안을 쓴다(DraftWriter, 250ms마다 확인). 마지막 변경 2초 뒤, 초안에 없는 첫 변경 10초 이내(연속 편집으로 미루지 못함). 실패하면 2·5·15초 뒤, 이후 30초마다 재시도하고 편집이 재시도를 미루지 않으며 session.draft_failure로 알린다. 정상 종료(SIGTERM·Ctrl+C) 때는 마지막 요청 응답 뒤 모든 세션을 즉시 초안으로 쓰고, 못 쓴 문서는 로그에 남긴다. 웹 자동 저장과 같은 문서 차례(최대 3초 대기 후 busy, 실패로 기록해 재시도)를 지키므로 한 리비전을 두 번 쓰지 않는다. 주기적 초안 쓰기는 차례가 잡힌 문서(저장 중 등)를 기다리지 않고 다음 확인(250ms 뒤)에 다시 시도하므로, 바쁜 문서가 다른 문서의 초안을 늦추지 않는다(실패로 세지 않음). 초안 쓰기(웹 자동 저장·서버 주기 쓰기·종료 전 쓰기)는 세션 표에서 그 순간의 사본만 떠 두고 표를 놓은 채 디스크에 쓴다. 디스크가 멈춰도 다른 문서의 요청과 같은 문서의 편집·읽기는 진행되며, 같은 문서의 차례를 기다리는 저장·닫기 등만 기다린다(최대 3초 후 busy). 쓰는 동안 들어온 편집은 초안에 들어갔다고 표시하지 않고(draft_revision은 쓴 리비전) 그 첫 편집부터 다시 일정을 센다. 쓰는 중인 깨끗한 세션은 자리 확보를 위해 닫지 않는다. 서버의 주기적 초안 쓰기와 종료 전 쓰기는 문서마다 별도 스레드에서 실행하므로 한 문서의 쓰기가 멈춰도 다른 문서의 초안은 계속 쓰이고, 쓰는 중인 문서는 다음 확인에서 다시 시작하지 않는다(종료는 멈춘 쓰기가 끝날 때까지 기다린다). 쓰는 동안 그 문서의 응답은 쓰기를 시작할 때 확인한 복구 상태를 보여 주고 저장소를 다시 확인하지 않으며, 파일 저장소의 초안 소유권 확인 잠금은 문서별이라 다른 문서의 초안 상태 확인을 막지 않는다. 정상 종료 때는 실행 중인 요청이 없고, 진행 중인 서버 초안 쓰기가 끝나기를 기다린 뒤 문서마다 차례를 최대 3초 기다린다. 웹은 session.draft_failure(누가·언제 재시도하는지, 시도 횟수, code·reason과 사용자 조치)를 그대로 표시하고, 기록하는 서비스에서는 직접 다시 초안을 쓰지 않고 서비스 재시도 시각 1초 뒤 문서를 다시 읽는다(읽기가 실패하면 2·5·15·30초 backoff로 다시 읽음). 문서를 읽을 때 세션 토큰을 먼저 확인해 화면의 view를 그 프로세스에 묶고, 이 읽기는 토큰이 같은 프로세스인지 확인하므로, 실패 중 API가 재시작되면 새 프로세스의 저장본을 받아들이지 않고 '중지'로 바꾼 뒤 그림을 화면에 둔 채 Reload를 요구한다. 필드가 없는 이전 v1 서비스에서는 페이지가 직접 재시도한다(필드·code·reason은 v1 안에서 추가되어 선택 사항). 버려진 초안이나 다른 프로세스 소유 초안은 덮어쓰지 않고(recovery_pending·draft_in_use로 실패·재시도) 초안은 만료되거나 자동 정리되지 않는다(복구·사본 복구·discard-draft로만 제거). CLI는 편집마다 커밋하므로 초안을 쓰지 않는다.
- 저장은 문서의 차례만 잡고 저장소(다른 프로세스의 저장 잠금 대기 포함)를 기다린다. 그동안 다른 문서 요청과 같은 문서의 편집은 진행되고, 저장은 요청한 리비전을 커밋한다. 커밋·초안을 다루는 작업(저장·자동 저장·닫기·복구·초안 버리기·사본)은 문서별 차례로 직렬화되며, 차례는 최대 3초, 다른 프로세스의 저장 잠금은 최대 5초 기다린 뒤 busy로 거절한다(아무것도 바꾸지 않음).
- 대기는 상한이 있지만 저장소 I/O 자체는 그렇지 않다. 생성·닫기·복구·초안 버리기·사본은 세션 표를 잡은 채 I/O를 하므로(초안 쓰기는 예외, 위 항목) 디스크가 멈추면 같은 프로세스의 다른 요청도 그만큼 기다린다. 실행 중인 request_id에 대한 request_in_progress 응답만은 이를 기다리지 않는다(별도의 작은 표로 확인).
- 저장 잠금과 초안 소유 잠금은 OS advisory lock(std File::lock, Unix flock)이다. Chemifree 프로세스끼리만 지켜지며 일부 네트워크 파일 시스템에서는 보장되지 않는다. locks/와 drafts/*.owner 파일은 의도적으로 지우지 않는다.
- 한 프로세스 안의 요청들은 초안 소유 잠금을 한 번에 하나씩 잡는다. OS 파일 잠금은 같은 프로세스의 다른 핸들도 거절하므로, 그러지 않으면 동시에 들어온 요청이 다른 요청의 잠깐 확인을 다른 프로세스의 소유로 오인해 버려진 초안을 Draft in use로 보였다(#8 조사 중 발견).
- 같은 데이터 디렉터리에 API 프로세스가 둘이면 같은 문서의 초안은 한쪽만 소유한다. 다른 쪽 autosave는 draft_in_use로 거절된다. 실시간 병합은 없다.
- 문서당 초안은 하나다. 버려지지 않은 초안이 있으면 새 작업의 자동 저장은 멈추고(화면에 '일시정지'로 표시) 사용자가 복구·버리기를 정해야 한다. 초안은 만료되지 않는다.
- 웹의 초안 상태는 서버 응답(session.draft_revision, recovery)만으로 판단한다. 페이지가 따로 기억하는 것은 대기 시간과 재시도 일정뿐이고, 문서가 바뀌면 처음부터 다시 센다. 문서를 떠나기 전에는 대기 중인 작업의 초안을 먼저 쓴다.
- request_id 재전송 기억은 프로세스 메모리(문서당 최근 64개, 생성·닫기는 프로세스 단위)에만 있다. 응답을 잃은 요청을 다시 물으면 이 재생 창 안에서만 원래 응답을 돌려주고, 그 밖이면 다시 실행된다. 웹은 응답을 받지 못한 저장을 같은 ID로 즉시 한 번, 진행 중이면 1초마다 최대 12번 더 묻고, 그래도 답이 없으면 실패가 아니라 'Save not confirmed'로 표시한다. 생성·사본 요청의 ID도 진행 중인 동안과 응답이 없을 때 유지한다. 그 사이 API가 재시작되면 재전송하지 않고(중복 생성 방지) 문서가 이미 생겼을 수 있다고 안내하며 목록을 새로 고친다. 확인은 사용자 몫이다.
- revision은 2^53 − 1까지다. 편집은 2^53 − 2에서 멈추고 마지막 번호는 버린 뒤 다시 여는 사본용으로 남긴다. 그 뒤 다른 저장을 따라갈 번호가 없으면 그 프로세스에서는 resource_limit으로 거절한다.
- 사본은 내용·ID 카운터만 가져가고 Undo 이력은 비운 채 revision 0에서 시작한다. 사본으로 저장하면 원본 세션은 닫히고(미저장 변경은 사본에만 남음) 원본은 마지막 저장본으로 다시 열린다. 원본 초안을 지울 수 없으면 원본 세션은 미저장 변경·초안과 함께 남고(closed: false), 웹은 사본 안내에서 그 사실과 원본 열기를 보여 준다(#7). 안내는 사본을 만든 순간의 사실이라 다른 문서로 넘어가거나 서비스 재시작을 알게 되면 지운다. 재시작은 쓰기 요청의 세션 토큰이 거절될 때 알게 되므로, 쓰기가 없으면 그때까지는 안내가 남는다.
- 세션 64개가 모두 열린 상태에서 사본이 들어갈 자리가 필요하면 미저장 변경이 없는 세션 중 ID가 가장 작은 것을 닫는다. 초안을 사본으로 복구할 때 사본 생성 자체는 다른 clean 세션이 없을 때만 원본을 퇴거한다. 초안 제거 중 다른 요청이 원본을 퇴거할 수도 있으며, source.closed는 응답을 기록할 때 원본 세션이 닫혔는지를 알린다(#6).
- 읽기 전용 저장소는 reason read_only로 알리지만, 읽기 전용으로 열기나 다른 위치에 저장하기는 없다. Chemifree 외 프로그램에 대한 파일 잠금은 없다.
- 삭제는 휴지통(trash/)으로 옮기는 것이다. 열린 사본에 미저장 변경이 있거나 복구 초안(버려진 것이든 다른 프로세스 소유든)이 있으면 거절하고, 저장 잠금과 초안 소유 잠금 아래에서 rename 한 번으로 옮긴다. 영구 삭제와 휴지통 비우기는 아직 없다. 다른 프로세스의 깨끗한 사본은 다음 접근에서 닫히고, 미저장 사본은 저장·초안으로 문서를 되살리지 못한다(save_conflict, document_not_found). 초안이 아직 없는 다른 프로세스의 미저장 작업은 CLI가 볼 수 없으므로, 그 작업은 사본 저장으로만 지킬 수 있다.
- 목록 검색·정렬은 Application이 한다(웹·CLI는 질의만 전달). 정렬 recent는 저장 파일의 수정 시각(벽시계) 기준이라, 시계 조정(시간 동기화로 시계가 뒤로 가는 경우 등) 사이에 저장된 문서는 순서가 바뀔 수 있다(WSL2에서 실제로 관찰). 이름 변경은 미저장 변경이 없는 문서에서만 즉시 커밋된다.
- 이름 변경·삭제·복원도 저장과 같은 문서 차례(최대 3초 후 busy)를 따르고, 실행 중인 같은 request_id는 즉시 request_in_progress를 받는다. 재전송 기록은 이름 변경이 문서별(세션), 삭제·복원이 프로세스별이다. 웹은 응답을 못 받으면 같은 request_id로 한 번 다시 묻고 진행 중이면 1초마다 묻는다. 그 뒤의 재시도는 새 요청이며, 첫 시도가 이미 반영됐다면 전제 조건(revision, 휴지통 여부)이 거절한다(revision_conflict, document_not_found).
- revision·ID 재사용 방지 기억은 프로세스 메모리에 있다. API가 재시작되면 웹은 문서를 다시 읽어 화면과 같은 내용일 때만 편집을 재전송하고(Undo/Redo 제외), 다르면 Reload를 요구한다. CLI는 매번 저장본에서 시작한다.
- request_id 재전송 기록은 원래 응답 전체를 보관한다(세션당 64개). 큰 문서를 많이 열면 메모리 사용이 커질 수 있다.
- 문서 목록은 저장된 각 문서를 전부 복원·검증한다. 문서가 많고 크면 목록 조회가 느릴 수 있다(잠금 밖에서 수행).
- 화면에서 만든 편집이 앞선 요청에 밀려 낡으면 revision_conflict로 거절되고 Reload를 안내한다(전하 ± 같은 상대 편집은 최신 상태 기준으로 계산).
- 문서당 화학 그래프·페이지는 하나다. 장면 인스턴스는 최대 20개이며 그룹과 단순 선·사각형·화살표 및 명시적 참조를 기록한다. 여러 그래프·페이지, 텍스트 등 고급 장면 객체와 반응 의미는 아직 없다. 화면 확대·이동은 위 P31의 로컬 웹 viewport이며 저장되는 문서 변환이 아니다.
- version 1 초안은 복구해도 그 세션의 다음 초안 쓰기나 저장 전까지 디스크에 version 1로 남는다(읽을 때마다 다시 옮김). migrated/의 보관본은 Chemifree가 지우거나 목록에 보이지 않으며, 정리는 사용자 몫이다.
- 캔버스는 포인터 중심이다. 키보드만으로 원자를 배치하는 접근 경로는 없다(인스펙터 편집과 단축키는 있음).
- CI의 browser job은 Ubuntu 24.04에서 잠근 playwright-core가 가리키는 Chromium을 시스템 라이브러리와 함께 설치하고, test:browser:routes와 test:browser를 재시도 없이 한 번씩 실행한다. route 검사가 실패해도 smoke는 실행한다. CHEMIFREE_SMOKE_NO_SKIPS=1이라 root 실행 등으로 건너뛴 단계가 있으면 실패한다. 통과·실패와 관계없이(빌드 실패 포함) results.json, build.log, environment.json, requests.log, api.log, web.log, 스크린샷(실패 시 failure.png)을 artifact로 14일 보관한다. 일부러 깨뜨린 빌드로 이 job이 실패하는지 확인한 기록은 verification/browser-ci.json에 있다. 포트 3001·5173을 쓰므로 한 러너에서 동시에 두 번 실행할 수 없다.
- 브라우저 smoke에서 초안 버리기·사본 저장 직후 API를 죽이는 단계는 그 작업이 뒤따라 보내는 목록 읽기 응답을 기다린 뒤 죽인다. CI(run 40652695710)에서 강제 종료가 이 읽기를 끊어 Vite 프록시가 502로 답해 한 번 실패했다. 제품 결함이 아니라 테스트 동기화 문제이며 같은 순서가 main에도 있었다.
- 브라우저 smoke의 '재시작 모의' 단계가 가끔 실패하던 문제(#8)는 제품 결함이 아니라 테스트 동기화 문제였다. Playwright 1.56.1은 마지막 page route가 사라지면(times: 1 route 소진, unroute) 요청 가로채기를 끈다. 그 순간 시작된 요청은 브라우저에 멈춘 채 서버에 닿지 않고 10초 뒤 클라이언트가 중단한다. smoke는 컨텍스트 전체에 통과용 route를 두어 가로채기를 끄지 않는다(scripts/lib/request-interception.mjs). npm run test:browser:routes가 Chemifree 코드 없이 이 경쟁을 재현한다. 재전송 편집 확인은 스피너 상태에만 기대지 않고 실제 200 응답을 기다린다. 실패하면 failure.png, requests.log, api.log(--log-requests), web.log를 남기고 임시 디렉터리를 지우지 않는다. 기록은 verification/browser-route-race.json.

## 추적 현황

현재 집계: 요구사항 33개(partial 23, not_implemented 10) · 부분 129개(implemented 84, partial 10, unverified 2, not_implemented 33) · conformance 사례 130개(passed 130: accept 94·reject 36, not_run 0, failed 0) · 공개 선언 2914개(구현 0, 단일 계획 할당 0)

이 커밋 기준 partial 요구사항은 MODEL-01, MODEL-02, MODEL-03, MODEL-04, CODEC-01, CODEC-02, CODEC-03, CODEC-05, CODEC-06, OPS-01, OPS-02, CHEM-01, CHEM-02, STEREO-01, LAYOUT-01, LAYOUT-02, LAYOUT-03, RENDER-01, RENDER-02, STYLE-01, API-01, QUALITY-01, CLEANROOM-01이고 나머지는 not_implemented다. 상태는 기록한 판단이며 검사가 판단의 옳음을 보장하지 않는다. 공개 저장소에 개인·공급자 자료가 없다는 점(CLEANROOM-01.2)과 사례 작성의 독립성(QUALITY-01.2)은 자동 검사가 없어 unverified다.

## 다음 구현 단위 제안

사용자 요청이 범위를 정한다. P11은 #34와 이전 초안 보관을 다룬 #35로, P12는 #36으로 병합됐다. P14의 마지막 구현은 #69로, P15의 수치 기반 구현은 #75로 병합됐고 각각 병합 후 main CI도 통과했다. PR·리뷰·병합 상태는 GitHub와 `docs/verification/review-history-batch2.md`에서 확인한다.

2026-11-10부터 실행 순서의 기준은 로드맵의 `tracks`(T0–T9, 이 문서 맨 위 절)다. T0는 시작했다(맨 위 "T0 진행" 절 둘). 다음 단위는 T0의 잠금 안 저장소 I/O 이동과 웹 표시이고, 그 뒤 구조 정리가 이어진다. 아래 목록은 그 순서에 넣지 않은 후보와 범위 메모다:

1. 저장·복구 후속(필요 시): 휴지통 영구 삭제·비우기, 초안 만료 정책(현재는 만료 없음), 읽기 전용 모드.
2. 형식 입출력: 구현된 MOL/SDF V2000·V3000, CDXML, CDX와 SMILES 부분을 유지한다. SMILES 이중결합 방향 `/`·`\`는 읽기(#221)와 쓰기(#224)가 병합됐고 고리 닫기 숫자나 방향족 결합의 표시만 거절한다. query·반응 SMILES, InChI import 및 고급 필드는 별도 작업이다(이슈 #249). 외부 형식의 거절·수정·손실을 항목별로 정하고 보고한다. 조용한 수정은 하지 않는다.
3. 화학 그래프 진단: 제한된 원자가·물성·방향족·그래프 동등성 검사와 부분구조 검색을 유지하고 더 넓은 모델을 검증한다. 고리·차수·수소 개수 같은 질의 조건은 먼저 기록 상태가 필요하다.
4. 편집기 확장: 고리 템플릿과 추가 장면 객체는 후속 범위다. P36 그래픽은 PNG 이미지(#216)까지 병합된 `in_progress`였고(2026-12-12 `done`으로 닫음, 위 "P36 마감" 참조), 사용자가 2026-11-07 세션에서 PNG 이미지 이후 P36을 중단시켰다. 다음 범위는 사용자의 다음 요청이 정한다. P31의 로컬 viewport와 bounded P32 선택·정렬·문서 변환은 완료했으며 뷰 상태와 저장되는 문서 geometry는 구분한다.
5. 사용자 인증·원격 배포는 별도 접근 제어 설계 후 진행.

명명·NMR·물성·고급 형식·Windows bridge·팀 서비스를 한꺼번에 넣지 않는다. 기능을 실제로 연결하고 검증한 뒤 capability 상태를 변경한다.

## 현재 구현·리뷰 규칙

2026-11-05 사용자 변경에 따라 구현 입력 제한은 **원본 DLL을 실행 엔진으로 쓰지 않는다**만 유지한다. 기존 인계·로컬 보조 인계·참조 명세 작업 공간에 적힌 이전 입력 제한을 대체한다.

PR마다 **Codex 리뷰 1회 + 독립 subagent 리뷰 1회**를 수행한다. 자동 Codex 리뷰가 그 1회이며, 독립 subagent는 구현자의 대화 이력이 없는 새 컨텍스트에서 사용자 요청·규칙·요구사항·결정·diff를 읽고 추상적이거나 미결정인 부분을 임의로 구현했는지와 코드 품질을 확인한다. 문서 변경이면 사용자 요청과의 일치 및 문서 간 일관성을 확인한다. 지적은 수정하거나 근거를 남기며 수정 후 추가 리뷰는 요구하지 않는다. Codex의 대기 포함 15분 제한과 현재 head의 필수 CI 성공, 병합 후 실제 main 커밋의 CI 확인은 유지한다. 3회 실패 시 PR 폐기·코드 재사용 금지·재구현 규칙은 없앴다. 과거 리뷰 이력과 당시의 재구현 기록은 현재 규칙이 아닌 역사적 기록이다. 세부 절차는 [기여 지침](../.github/CONTRIBUTING.md)을 따른다.

## 세션을 시작할 때 붙여 넣을 예시

~~~text
이 Chemifree 프로젝트를 이어서 진행해줘.
AGENTS.md, docs/HANDOFF.ko.md와 존재하면 private/SESSION_CONTEXT.ko.md를 먼저 읽어.
첫 수직 기능(생성 → 편집 → Undo/Redo → 저장 → 다시 열기)은 완료됐으니
현재 코드·CI 상태를 확인하고, 다음 범위로 <원하는 기능>을 구현해줘.
원본 DLL을 실행 엔진으로 쓰지 마.
PR마다 Codex 리뷰 1회와 독립 subagent 리뷰 1회를 하고 지적을 처리해.
~~~

프로젝트 지침을 세션 시작 시 읽는 동작은 [공식 OpenAI 문서](https://learn.chatgpt.com/docs/agent-configuration/agents-md)에 설명되어 있다. 작업 재개에는 파일과 현재 Git 상태를 기준으로 사용하며, 과거 채팅 전체가 새 컨텍스트에 들어왔다고 가정하지 않는다.

## P35e caption run 크기 후속

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

독립 caption run의 `size_pt`는 null/생략이면 문서 label_size_pt를 동적으로 상속하고,
명시하면 기존 LABEL_SIZE_RANGE의 유한 4–72 pt를 쓴다. sub/sup 크기와 baseline 이동은
각 run의 유효 크기를 기준으로 한다. native v13은 current/history의 nullable size_pt가
필수이며 v8–12는 상속으로 이동한다. 이전 header 안의 size_pt는 거절하며 원본 바이트
보존 정책과 64 MiB 파일 한도는 유지한다. run metadata 예약은 96→128 byte다.
P35는 in_progress이며 atom/Et·color·wrapping·clipboard는 이 변경 범위 밖이다.
회귀 코드는 작성했으며 격리 실행 결과는 부모 검증 단계에서 기록한다.
세부: [P35e 기록](verification/p35e-caption-run-size.md).

## P35f caption run 색상 후속

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

독립 caption run의 `color`는 null/생략이면 현재 theme foreground를 동적으로 상속한다.
명시 override는 대문자 ASCII hex의 불투명 sRGB `#RRGGBB`만 받으며 테마 전환에도 고정된다.
검정 `#000000`과 상속은 구별한다. alpha/CSS 표현식·palette 등록·atom/Et label 색상은 범위 밖이다.
기존 script/font/size/alignment 및 UI/HTTP/CLI/SVG·undo/replay/save/draft/loss를 유지한다.
native v14는 current/history의 nullable color가 필수이며 v8–13은 상속으로 이동한다.
이전 header의 color는 null도 거절하며 원본 byte 보존을 유지한다. metadata 상한은
기본89+size29+color18=136 byte이므로 run 예약을128→160으로 올렸고 history 경계 fixture도 재계산했다.
P35는 in_progress다. 회귀는 작성했으며 구현 agent는 포맷/diff만 실행했다.
테스트/빌드/cargo check/browser 및 리뷰 결과는 부모의 격리 검증 후 기록한다.
세부: [P35f 기록](verification/p35f-caption-run-color.md).

## P35g: 독립 caption run underline

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

`underline` boolean을 전체 run 값으로 추가했다. 생략=false, snapshot은 명시적 bool,
null/다른 타입은 invalid_request다. UI Off/On·CLI 표시·undo/replay·save/recovery를 공유한다.
Native v15 current/history는 strict bool이며 v8–14는 false로 이동하고 exact-byte archive를 유지한다.
밑줄은 font decoration 대신 실제 SVG 문자 start/end의 min/max로 정한 filled rect다.
기준선+rendered size/12, 두께 size/16이며 glyph와 union해 fit/selection/hit에 포함한다.
zero advance는 폭0, text advance/anchor는 바꾸지 않는다. metadata 최대154로 기존160 예약 유지.
P35는 in_progress다. 구현 agent는 build/test/cargo check/browser를 실행하지 않았다.
격리 검증과 리뷰 결과는 [P35g 기록](verification/p35g-caption-run-underline.md)에 후속 기록한다.

### P35h 후보: 독립 caption run outline

당시 기록 표지: 이 절(P35i 문단 포함)의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

outline bool(생략 false)과 기존 run 속성/advance/anchor 보존, 효과 색상의 hollow SVG glyph stroke(실효 크기/16, round join)를 구현했다. 이 치수는 Chemifree 독립 정책이며 밑줄은 기존 filled rectangle이다. stroke를 제외하는 getBBox 대신 run별 bbox에 stroke/2를 합친 ink bounds를 fit/selection/hit에서 공유한다. native v16 strict current/history, v8–15 false migration와 exact-byte document/draft archive, metadata170≤176 물리 예약·false160/true192 admission 및8MiB outline106/107 경계를 반영했다. 최대999 caption content<48MiB 및64MiB 저장/초안 회귀를 작성했다. UI/HTTP/CLI/replay/undo/redo/save/draft 및 Unicode/RTL/ligature/emoji/공백/zero advance 실제 브라우저 회귀는 작성했으나 구현 에이전트는 테스트·빌드·cargo check·브라우저·skill gate를 실행하지 않았다. 부모의 격리 검증과 두 리뷰는 대기 중이다. P35는 in_progress, external caption roundtrip은 미지원이다. docs/verification/p35h-caption-run-outline.md 참조.

P35h 리뷰 보완: 물리 encoding 예약176(실제최대170)과 admission(false160/true192)을 분리해 v15 최대109개 업데이트의 최신undo/redo와 기존current-content 허용을 보존한다. 48/8MiB는 admission이며 wrapper·ID·JSON escaping 포함 각 물리 항≤admission×11/10이므로 전체≤61.6MiB<64MiB다. 최악v15메타154의109개 undo/redo×document/draft·원본archive 회귀를 추가했고 중복assert 메시지 컴파일 오류를 수정했다. cargo fmt --all/check와 diff check만 실행하며 실행 검증은 부모 담당이다.


P35i: 독립 caption run `shadow` bool(생략 false), +1,+1 pt/opacity0.35/blur0 및 기존 outline·underline·효과색상 조합, actual viewport provenance를 따르는 ink bounds와 native v17 strict/v8–16 false migration을 구현한다. v16 admission은 유지하며 물리 metadata192-byte 예약의 전체 상한은61,421,978 bytes(<64MiB)다. P35는 in_progress이며 외부 caption 호환·legacy rendering equivalence는 주장하지 않는다. 구현 에이전트는 테스트·빌드·cargo check·browser·skill gate를 실행하지 않았고 부모 격리 검증과 리뷰는 대기다. [P35i 기록](verification/p35i-caption-run-shadow.md).


## P35l — 화학 라벨 밑줄 (작성, 검증 미실행)

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

문서 `label_underline: bool`(기본 false)을 설정/환경 설정/HTTP/CLI/undo/replay와
native v20에 연결했다. atom/query/H/count/isotope/charge와 기존 Et 텍스트에만
실제 SVG 문자 start/end advance 기반 rect를 그리며 baseline+size/12,
두께 size/16이다. glyph+rect union이 trim/hit/selection/fit에 공유된다.
radical/attachment/caption과 graph/stereo/좌표는 독립이다. v1–19는 false로
마이그레이션하고 원시 바이트를 보존한다. 기존 v16–19 이력/64MiB 상한과
외부 내보내기 drawing_settings 손실을 유지한다. P35는 in_progress다.
사용자 지시에 따라 tests/build/cargo check/browser는 실행하지 않았고
fmt/diff만 수행한다. 검증 목록: docs/verification/p35l-label-underline.md.

## P35m: chemical label outline (in_progress)

`label_outline: bool` 기본 false를 문서·설정·preferences·HTTP·CLI·undo/replay·
저장/복구에 연결했다. 화학 symbol/query/H/count/isotope/charge/Et만 hollow stroke
(size/16, round join)로 그리며 underline rect는 filled, caption/radical/attachment는
독립이다. mounted SVG 측정과 정확한 source metric key, document/font/viewport
provenance를 유지하고 glyph ink에 size/32만 더해 공통 geometry에 쓴다.
native v21은 모든 current/history settings에서 boolean을 요구하며 v1–20은
생략→false, 원본 바이트 archive, v22 거절이다. clipboard/template 생략은 false다.
추가한 strict-format/application/client/browser checks는 CI에 등록했지만 사용자
지시로 build/test/cargo check/browser는 실행하지 않았다. fmt/diff만 실행한다.
P35는 계속 in_progress이며 다음 세션에서 정식 검증과 독립 리뷰가 필요하다. 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).


## P35n chemical label shadow (in progress)

당시 기록 표지: 이 절의 상태와 미실행·대기 문구는 작성 당시 기록이며 P35는 이후 bounded 범위에서 `done`이 되었다([로드맵](roadmap/implementation-roadmap.json) 참조).

- `feat/p35n-label-shadow` starts from main #198 / `59a1acd` in the separate
  `chemifree-p35n` worktree. `label_shadow` defaults false and follows P35i's
  documented Chemifree policy: +1,+1 pt, opacity .35, no blur.
- One canvas-wide composited group paints all chemical shadows before foreground.
  Glyph fill/outline and underline rectangles are copied; radical/attachment and
  independent caption appearance, chemical graph and stereo stay unchanged.
- Shared measured ink bounds include translated copies; normal 400/500 needs
  actual SVG metrics too. Existing document/font/viewport provenance gates apply.
- Native v22 current/history is strict, v1–21 false migration keeps exact archives,
  future23 is refused. Clipboard/template omission means false; malformed explicit
  values are refused and style matching includes the field.
- v16–21 admission is unchanged. Physical settings reserve320 bytes; total bound
  is61,434,842 (<64MiB), with at most12,864 additional bytes over P35m's bound.
- Browser/client/application/native checks are authored and CI-registered. User
  prohibited tests/build/cargo check/browser and skill gates for implementation;
  only formatting/diff inspection were performed. Parent verification and both
  required PR reviews remain pending. P35 remains `in_progress`.
