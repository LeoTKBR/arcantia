// Class SocialDisplay.SocialAIController
// Size: 0x458 (Inherited: 0x350)
struct ASocialAIController : AAIController {
	char pad_350[0x108]; // 0x350(0x108)

	void SetRequestedSpeed(float InSpeed); // Function SocialDisplay.SocialAIController.SetRequestedSpeed // (Native|Public|BlueprintCallable) // @ game+0x3882cf0
	enum class EPathFollowingRequestResult PlayerMoveToDestination(struct FVector& Dest, float AcceptanceRadius, bool bStopOnOverlap, bool bUsePathfinding, bool bProjectDestinationToNavigation, bool bCanStrafe, struct UObject* FilterClass, bool bAllowPartialPaths); // Function SocialDisplay.SocialAIController.PlayerMoveToDestination // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x3882a60
	float GetRequestedSpeed(); // Function SocialDisplay.SocialAIController.GetRequestedSpeed // (Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x3882a20
	float GetPathDistanceToGoal(); // Function SocialDisplay.SocialAIController.GetPathDistanceToGoal // (Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x38829e0
};

// Class SocialDisplay.SocialAgentComponent
// Size: 0x118 (Inherited: 0xd0)
struct USocialAgentComponent : UActorComponent {
	char pad_D0[0x40]; // 0xd0(0x40)
	float m_FOV; // 0x110(0x04)
	bool m_participatesInCollisionAvoidance; // 0x114(0x01)
	char pad_115[0x3]; // 0x115(0x03)
};

// Class SocialDisplay.SocialAgentObstacleComponent
// Size: 0x128 (Inherited: 0x118)
struct USocialAgentObstacleComponent : USocialAgentComponent {
	char pad_118[0x10]; // 0x118(0x10)
};

// Class SocialDisplay.SocialAgentPathFollowerComponent
// Size: 0x260 (Inherited: 0x128)
struct USocialAgentPathFollowerComponent : USocialAgentPawnComponent {
	char pad_128[0x138]; // 0x128(0x138)
};

// Class SocialDisplay.SocialAgentPawnComponent
// Size: 0x128 (Inherited: 0x118)
struct USocialAgentPawnComponent : USocialAgentComponent {
	char pad_118[0x8]; // 0x118(0x08)
	int32_t m_avoidLOD; // 0x120(0x04)
	char pad_124[0x4]; // 0x124(0x04)

	void OnActorHit(struct AActor* SelfActor, struct AActor* OtherActor, struct FVector NormalImpulse, struct FHitResult& Hit); // Function SocialDisplay.SocialAgentPawnComponent.OnActorHit // (Final|Native|Protected|HasOutParms|HasDefaults) // @ game+0x1ac5b90
};

// Class SocialDisplay.SocialDisplayManager
// Size: 0x88 (Inherited: 0x28)
struct USocialDisplayManager : UCrowdManagerBase {
	char pad_28[0x48]; // 0x28(0x48)
	float m_lookAheadTime; // 0x70(0x04)
	float m_borderLookAheadTime; // 0x74(0x04)
	bool m_logConstraintAllocation; // 0x78(0x01)
	bool m_logAgentPairs; // 0x79(0x01)
	bool m_enableAgentSelection; // 0x7a(0x01)
	bool m_drawVelocityObstacles; // 0x7b(0x01)
	bool m_drawOptimalConstraints; // 0x7c(0x01)
	bool m_drawPenetratingConstraints; // 0x7d(0x01)
	char pad_7E[0x2]; // 0x7e(0x02)
	uint32_t m_debugFrameCount; // 0x80(0x04)
	int32_t m_debugFrameOffset; // 0x84(0x04)
};

// Class SocialDisplay.SocialFollowingComponent
// Size: 0x750 (Inherited: 0x2a0)
struct USocialFollowingComponent : UPreferredNavDataPathFollowingComponent {
	struct USocialAgentPawnComponent* m_agent; // 0x2a0(0x08)
	char pad_2A8[0x4a8]; // 0x2a8(0x4a8)

	void OnMovementUpdated(float i_deltaSeconds, struct FVector i_oldLocation, struct FVector i_oldVelocity); // Function SocialDisplay.SocialFollowingComponent.OnMovementUpdated // (Final|Native|Protected|HasDefaults) // @ game+0x3883070
};

// Class SocialDisplay.SocialMultiAgentComponent
// Size: 0xe0 (Inherited: 0xd0)
struct USocialMultiAgentComponent : UActorComponent {
	struct TArray<struct FSocialMultiAgentMember> MemberAgents; // 0xd0(0x10)
};

// Class SocialDisplay.SocialNavigatorController
// Size: 0x508 (Inherited: 0x4d8)
struct ASocialNavigatorController : ASocialTravelerController {
	char pad_4D8[0x30]; // 0x4d8(0x30)
};

// Class SocialDisplay.SocialSplineController
// Size: 0x4e0 (Inherited: 0x4d8)
struct ASocialSplineController : ASocialTravelerController {
	char pad_4D8[0x8]; // 0x4d8(0x08)
};

// Class SocialDisplay.SocialTravelerController
// Size: 0x4d8 (Inherited: 0x458)
struct ASocialTravelerController : ASocialAIController {
	char pad_458[0x80]; // 0x458(0x80)
};

// Class SocialDisplay.SplineFollowingComponent
// Size: 0x380 (Inherited: 0x270)
struct USplineFollowingComponent : UPathFollowingComponent {
	struct USocialAgentPawnComponent* Agent; // 0x270(0x08)
	char pad_278[0x108]; // 0x278(0x108)
};

