// Class DirectorCam.CameraStackBehaviorUserDollyZoomInput
// Size: 0x268 (Inherited: 0x1e8)
struct UCameraStackBehaviorUserDollyZoomInput : UCameraStackBehaviorDollyZoom {
	float ZoomSpeed; // 0x1e8(0x04)
	char pad_1EC[0x4]; // 0x1ec(0x04)
	struct UCurveFloat* InputMappingCurve; // 0x1f0(0x08)
	float MinGamepadInputForAcceleration; // 0x1f8(0x04)
	float AccelerationSpeedFactor; // 0x1fc(0x04)
	float AccelerationEaseSpeed; // 0x200(0x04)
	float DecelerationEaseSpeed; // 0x204(0x04)
	float FilterFrequency; // 0x208(0x04)
	float FilterDampingRatio; // 0x20c(0x04)
	struct FCameraOptionName SensitivityOptionName; // 0x210(0x08)
	struct FCameraOptionName AccelerationOptionName; // 0x218(0x08)
	struct FCameraOptionName FilteringOptionName; // 0x220(0x08)
	struct FCameraOptionName SwitchRollAndZoomInputOptionName; // 0x228(0x08)
	char pad_230[0x38]; // 0x230(0x38)
};

// Class DirectorCam.CameraStackBehaviorUserFocusDistanceInput
// Size: 0x230 (Inherited: 0x1b8)
struct UCameraStackBehaviorUserFocusDistanceInput : UCameraStackBehaviorBlend {
	float FocusDistanceSpeed; // 0x1b8(0x04)
	char pad_1BC[0x4]; // 0x1bc(0x04)
	struct UCurveFloat* InputMappingCurve; // 0x1c0(0x08)
	float MinGamepadInputForAcceleration; // 0x1c8(0x04)
	float AccelerationSpeedFactor; // 0x1cc(0x04)
	float AccelerationEaseSpeed; // 0x1d0(0x04)
	float DecelerationEaseSpeed; // 0x1d4(0x04)
	float FilterFrequency; // 0x1d8(0x04)
	float FilterDampingRatio; // 0x1dc(0x04)
	struct FCameraOptionName SensitivityOptionName; // 0x1e0(0x08)
	struct FCameraOptionName AccelerationOptionName; // 0x1e8(0x08)
	struct FCameraOptionName FilteringOptionName; // 0x1f0(0x08)
	char pad_1F8[0x38]; // 0x1f8(0x38)
};

// Class DirectorCam.CameraStackBehaviorUserMoveInput
// Size: 0x2c0 (Inherited: 0x1b8)
struct UCameraStackBehaviorUserMoveInput : UCameraStackBehaviorBlend {
	bool bMoveCameraBoomRelativeToArm; // 0x1b8(0x01)
	char pad_1B9[0x3]; // 0x1b9(0x03)
	float DollyTruckSpeed; // 0x1bc(0x04)
	float PedestalSpeed; // 0x1c0(0x04)
	bool bDollyInLocalSpace; // 0x1c4(0x01)
	bool bTruckInLocalSpace; // 0x1c5(0x01)
	bool bPedestalInLocalSpace; // 0x1c6(0x01)
	char pad_1C7[0x1]; // 0x1c7(0x01)
	struct UCurveFloat* InputMappingCurve; // 0x1c8(0x08)
	float MinGamepadInputForAcceleration; // 0x1d0(0x04)
	float AccelerationSpeedFactor; // 0x1d4(0x04)
	float AccelerationEaseSpeed; // 0x1d8(0x04)
	float DecelerationEaseSpeed; // 0x1dc(0x04)
	float FilterFrequency; // 0x1e0(0x04)
	float FilterDampingRatio; // 0x1e4(0x04)
	struct FCameraOptionName SensitivityOptionName; // 0x1e8(0x08)
	struct FCameraOptionName AccelerationOptionName; // 0x1f0(0x08)
	struct FCameraOptionName PedestalSensitivityOptionName; // 0x1f8(0x08)
	struct FCameraOptionName PedestalAccelerationOptionName; // 0x200(0x08)
	struct FCameraOptionName FilteringOptionName; // 0x208(0x08)
	struct FCameraOptionName DollyInLocalSpaceOptionName; // 0x210(0x08)
	struct FCameraOptionName TruckInLocalSpaceOptionName; // 0x218(0x08)
	struct FCameraOptionName PedestalInLocalSpaceOptionName; // 0x220(0x08)
	char pad_228[0x98]; // 0x228(0x98)
};

// Class DirectorCam.CameraStackBehaviorUserRollInput
// Size: 0x238 (Inherited: 0x1b8)
struct UCameraStackBehaviorUserRollInput : UCameraStackBehaviorBlend {
	float RollSpeed; // 0x1b8(0x04)
	char pad_1BC[0x4]; // 0x1bc(0x04)
	struct UCurveFloat* InputMappingCurve; // 0x1c0(0x08)
	float MinGamepadInputForAcceleration; // 0x1c8(0x04)
	float AccelerationSpeedFactor; // 0x1cc(0x04)
	float AccelerationEaseSpeed; // 0x1d0(0x04)
	float DecelerationEaseSpeed; // 0x1d4(0x04)
	struct FCameraOptionName SensitivityOptionName; // 0x1d8(0x08)
	struct FCameraOptionName AccelerationOptionName; // 0x1e0(0x08)
	struct FCameraOptionName SwitchRollAndZoomInputOptionName; // 0x1e8(0x08)
	char pad_1F0[0x48]; // 0x1f0(0x48)
};

// Class DirectorCam.CameraStackBehaviorUserZoomInput
// Size: 0x238 (Inherited: 0x1b8)
struct UCameraStackBehaviorUserZoomInput : UCameraStackBehaviorBlend {
	float ZoomSpeed; // 0x1b8(0x04)
	char pad_1BC[0x4]; // 0x1bc(0x04)
	struct UCurveFloat* InputMappingCurve; // 0x1c0(0x08)
	float MinGamepadInputForAcceleration; // 0x1c8(0x04)
	float AccelerationSpeedFactor; // 0x1cc(0x04)
	float AccelerationEaseSpeed; // 0x1d0(0x04)
	float DecelerationEaseSpeed; // 0x1d4(0x04)
	float FilterFrequency; // 0x1d8(0x04)
	float FilterDampingRatio; // 0x1dc(0x04)
	struct FCameraOptionName SensitivityOptionName; // 0x1e0(0x08)
	struct FCameraOptionName AccelerationOptionName; // 0x1e8(0x08)
	struct FCameraOptionName FilteringOptionName; // 0x1f0(0x08)
	struct FCameraOptionName SwitchRollAndZoomInputOptionName; // 0x1f8(0x08)
	char pad_200[0x38]; // 0x200(0x38)
};

// Class DirectorCam.CameraStackDirectorCamArmOriginLockOnTargetGetter
// Size: 0xb0 (Inherited: 0xb0)
struct UCameraStackDirectorCamArmOriginLockOnTargetGetter : UCameraStackSecondaryTargetGetterBlend {
};

// Class DirectorCam.CameraStackDirectorCamFocusDistanceLockOnTargetGetter
// Size: 0xb0 (Inherited: 0xb0)
struct UCameraStackDirectorCamFocusDistanceLockOnTargetGetter : UCameraStackSecondaryTargetGetterBlend {
};

// Class DirectorCam.DirectorCamController
// Size: 0x5b0 (Inherited: 0x5b0)
struct ADirectorCamController : APlayerController {
};

// Class DirectorCam.DirectorCamPawn
// Size: 0x3e0 (Inherited: 0x2a8)
struct ADirectorCamPawn : APawn {
	struct UPawnMovementComponent* MovementComponent; // 0x2a8(0x08)
	struct USphereComponent* CollisionComponent; // 0x2b0(0x08)
	struct UCameraComponent* CameraComponent; // 0x2b8(0x08)
	bool bUsePhotoMode; // 0x2c0(0x01)
	char pad_2C1[0x7]; // 0x2c1(0x07)
	struct UPhotoModeConfig* PhotoModeConfig; // 0x2c8(0x08)
	char pad_2D0[0x110]; // 0x2d0(0x110)

	void UpdateOptionsMenu(); // Function DirectorCam.DirectorCamPawn.UpdateOptionsMenu // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	bool ShouldShowFilmGrainOption(); // Function DirectorCam.DirectorCamPawn.ShouldShowFilmGrainOption // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x27ce210
	bool ShouldShowChromaticAberrationOption(); // Function DirectorCam.DirectorCamPawn.ShouldShowChromaticAberrationOption // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x27ce1e0
	bool ShouldEnablePoseOption(); // Function DirectorCam.DirectorCamPawn.ShouldEnablePoseOption // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x27ce1b0
	void SetUsePhotoModePose(bool bUsePhotoModePose, struct UAnimSequenceBase* PoseAnimation, bool bEquipWandForPose); // Function DirectorCam.DirectorCamPawn.SetUsePhotoModePose // (Final|Native|Public|BlueprintCallable) // @ game+0x27ce0a0
	void SetUsePhotoModeExtraExposureCompensation(bool bUsePhotoModeValue); // Function DirectorCam.DirectorCamPawn.SetUsePhotoModeExtraExposureCompensation // (Final|Native|Public|BlueprintCallable) // @ game+0x27ce010
	void SetUsePhotoModeDisplaySaturation(bool bUsePhotoModeValue); // Function DirectorCam.DirectorCamPawn.SetUsePhotoModeDisplaySaturation // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdf80
	void SetUsePhotoModeDisplayContrast(bool bUsePhotoModeValue); // Function DirectorCam.DirectorCamPawn.SetUsePhotoModeDisplayContrast // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdef0
	void SetUsePhotoMode(bool InUsePhotoMode); // Function DirectorCam.DirectorCamPawn.SetUsePhotoMode // (Final|Native|Public|BlueprintCallable) // @ game+0x27cde60
	void SetRoll(float InNewRoll); // Function DirectorCam.DirectorCamPawn.SetRoll // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdde0
	void SetPhotoModeExtraExposureCompensationValue(float NewValue); // Function DirectorCam.DirectorCamPawn.SetPhotoModeExtraExposureCompensationValue // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdd60
	void SetPhotoModeDisplaySaturationValue(float NewValue); // Function DirectorCam.DirectorCamPawn.SetPhotoModeDisplaySaturationValue // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdce0
	void SetPhotoModeDisplayContrastValue(float NewValue); // Function DirectorCam.DirectorCamPawn.SetPhotoModeDisplayContrastValue // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdc60
	void SetHidePlayer(bool bShouldHidePlayer); // Function DirectorCam.DirectorCamPawn.SetHidePlayer // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdbd0
	void SetHideNPC(bool bShouldHideNPC); // Function DirectorCam.DirectorCamPawn.SetHideNPC // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdb40
	void SetFOV(float InNewFOV); // Function DirectorCam.DirectorCamPawn.SetFOV // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd9b0
	void SetFocusDistance(float InFocusDistance); // Function DirectorCam.DirectorCamPawn.SetFocusDistance // (Final|Native|Public|BlueprintCallable) // @ game+0x27cdac0
	void SetFocalLength(int32_t InFocalLength); // Function DirectorCam.DirectorCamPawn.SetFocalLength // (Final|Native|Public|BlueprintCallable) // @ game+0x27cda30
	void OnToggleRuleOfThirds(); // Function DirectorCam.DirectorCamPawn.OnToggleRuleOfThirds // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnPhotoModeReset(); // Function DirectorCam.DirectorCamPawn.OnPhotoModeReset // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd990
	void LoadAsset(struct TSoftObjectPtr<UObject> Asset, struct FName ID, bool bUseBlockingLoad); // Function DirectorCam.DirectorCamPawn.LoadAsset // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd800
	bool GetUsePhotoMode(); // Function DirectorCam.DirectorCamPawn.GetUsePhotoMode // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x27cd7d0
	struct FFloatRange GetFOVRange(); // Function DirectorCam.DirectorCamPawn.GetFOVRange // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd760
	int32_t GetFocalLength(); // Function DirectorCam.DirectorCamPawn.GetFocalLength // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x27cd7a0
	void EnableCameraInput(); // Function DirectorCam.DirectorCamPawn.EnableCameraInput // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd740
	void ClosePhotoMode(); // Function DirectorCam.DirectorCamPawn.ClosePhotoMode // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd720
	void ClearAndDisableCameraInput(); // Function DirectorCam.DirectorCamPawn.ClearAndDisableCameraInput // (Final|Native|Public|BlueprintCallable) // @ game+0x27cd700
	void BP_OnAssetLoaded(struct UObject* Asset, struct FName ID); // Function DirectorCam.DirectorCamPawn.BP_OnAssetLoaded // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
};

// Class DirectorCam.DirectorCamSettings
// Size: 0x78 (Inherited: 0x28)
struct UDirectorCamSettings : UObject {
	struct TSoftClassPtr<ADirectorCamController> PlayerControllerClass; // 0x28(0x28)
	struct TSoftClassPtr<ADirectorCamPawn> PawnClass; // 0x50(0x28)
};

// Class DirectorCam.PhotoModeConfig
// Size: 0x80 (Inherited: 0x30)
struct UPhotoModeConfig : UDataAsset {
	struct TArray<struct FPhotoModePostProcessEntry> PostProcessFilters; // 0x30(0x10)
	struct TArray<struct FPhotoModeFrame> Frames; // 0x40(0x10)
	struct TArray<struct FPhotoModeLogo> Logos; // 0x50(0x10)
	struct TArray<struct FPhotoModePose> MalePoses; // 0x60(0x10)
	struct TArray<struct FPhotoModePose> FemalePoses; // 0x70(0x10)
};

// Class DirectorCam.PhotoModePostProcess
// Size: 0x620 (Inherited: 0x30)
struct UPhotoModePostProcess : UDataAsset {
	struct FPostProcessSettings Settings; // 0x30(0x5f0)
};

