// AnimBlueprintGeneratedClass BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C
// Size: 0x1098 (Inherited: 0x980)
struct UBipedCharacter_Retargeted_AnimBP_C : UBiped_AnimInstance {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x980(0x08)
	struct FAnimNode_Root AnimGraphNode_Root; // 0x988(0x30)
	struct FAnimNode_AbilityAnimPlayer AnimGraphNode_AbilityAnimPlayer; // 0x9b8(0xb0)
	struct FAnimNode_StateResult AnimGraphNode_StateResult; // 0xa68(0x30)
	struct FAnimNode_StateMachine AnimGraphNode_StateMachine; // 0xa98(0xb0)
	char pad_B48[0x8]; // 0xb48(0x08)
	struct FAnimNode_RequestedLayerBlend AnimGraphNode_RequestedLayerBlend; // 0xb50(0xb0)
	struct FAnimNode_LinkedAnimGraph AnimGraphNode_SubInstance; // 0xc00(0xa0)
	struct FAnimNode_SequenceEvaluator AnimGraphNode_SequenceEvaluator; // 0xca0(0x50)
	struct FAnimNode_IKMasterNode AnimGraphNode_IKMasterNode; // 0xcf0(0x1b0)
	struct FAnimNode_BlendListByBool AnimGraphNode_BlendListByBool; // 0xea0(0xa0)
	struct FAnimNode_AvaInertialization AnimGraphNode_AvaInertialization; // 0xf40(0x80)
	struct FAnimNode_LinkedAnimGraph AnimGraphNode_LinkedAnimGraph; // 0xfc0(0xa0)
	float __CustomProperty_Alpha_2472CE0342E67777AB312F9301949E2F; // 0x1060(0x04)
	float MinHipMultiplier; // 0x1064(0x04)
	float MaxHipMultiplier; // 0x1068(0x04)
	int32_t ShowIKFloorContact; // 0x106c(0x04)
	struct FVector GazeTargetWS; // 0x1070(0x0c)
	float GazeTargetWeight; // 0x107c(0x04)
	struct UAnimationComponent* AnimComp; // 0x1080(0x08)
	float ShoulderFixupAlpha; // 0x1088(0x04)
	bool bUsePoseOverride; // 0x108c(0x01)
	char pad_108D[0x3]; // 0x108d(0x03)
	struct UAnimSequenceBase* OverridePose; // 0x1090(0x08)

	void AnimGraph(struct FPoseLink& AnimGraph); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.AnimGraph // (HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void SetHipMultipliers(float DeltaTime); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.SetHipMultipliers // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void AnimNotify_PickUpPocket(); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.AnimNotify_PickUpPocket // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BlueprintUpdateAnimation(float DeltaTimeX); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.BlueprintUpdateAnimation // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void SetUsePhotoModePose(bool InUsePhotoModePose, struct UAnimSequenceBase* PoseAnimation); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.SetUsePhotoModePose // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BipedCharacter_Retargeted_AnimBP(int32_t EntryPoint); // Function BipedCharacter_Retargeted_AnimBP.BipedCharacter_Retargeted_AnimBP_C.ExecuteUbergraph_BipedCharacter_Retargeted_AnimBP // (Final|UbergraphFunction) // @ game+0x3c2e300
};

