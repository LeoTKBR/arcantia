// Enum TemplateSequence.ETemplateSectionPropertyScaleType
enum class ETemplateSectionPropertyScaleType : uint8 {
	FloatProperty = 0,
	TransformPropertyLocationOnly = 1,
	TransformPropertyRotationOnly = 2,
	ETemplateSectionPropertyScaleType_MAX = 3
};

// ScriptStruct TemplateSequence.TemplateSectionPropertyScale
// Size: 0xc8 (Inherited: 0x0)
struct FTemplateSectionPropertyScale {
	struct FGuid ObjectBinding; // 0x0(0x10)
	struct FMovieScenePropertyBinding PropertyBinding; // 0x10(0x14)
	enum class ETemplateSectionPropertyScaleType PropertyScaleType; // 0x24(0x04)
	struct FMovieSceneFloatChannel FloatChannel; // 0x28(0xa0)
};

// ScriptStruct TemplateSequence.TemplateSequenceBindingOverrideData
// Size: 0xc (Inherited: 0x0)
struct FTemplateSequenceBindingOverrideData {
	struct TWeakObjectPtr<struct UObject> Object; // 0x0(0x08)
	bool bOverridesDefault; // 0x8(0x01)
	char pad_9[0x3]; // 0x9(0x03)
};

