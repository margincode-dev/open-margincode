"""Course marks for a secondary school teacher's gradebook."""

from dataclasses import dataclass, field

EXCUSED = "excused"
LETTERS = [(90, "A"), (80, "B"), (70, "C"), (60, "D")]
WEIGHTS = {"homework": 20, "quizzes": 30, "exams": 50}


@dataclass
class Student:
    """A pupil and their marks out of 100, listed by category.

    A mark of None means the work was not handed in.
    """

    name: str
    scores: dict = field(default_factory=dict)


def record_score(student, category, score):
    """Add one mark, checking that it is sensible."""
    if category not in WEIGHTS:
        raise ValueError(f"unknown category: {category}")
    if isinstance(score, (int, float)) and not 0 <= score <= 100:
        raise ValueError("score must be between 0 and 100")
    student.scores.setdefault(category, []).append(score)


def final_grade(student, weights=WEIGHTS):
    """The weighted course mark out of 100, to one decimal place."""
    total_weight = sum(weights.values())
    if total_weight <= 0:
        raise ValueError("weights must add up to more than zero")
    total = 0.0
    for category, weight in weights.items():
        scores = student.scores.get(category, [])
        marks = [0 if score is None else score for score in scores if score != EXCUSED]
        if scores and not marks:
            total_weight -= weight
            continue
        if category == "quizzes" and len(marks) > 1:
            marks.remove(min(marks))
        average = sum(marks) / len(marks) if marks else 0
        total += average * weight
    if total_weight == 0:
        return 0.0
    return round(total / total_weight, 1)


def letter(grade):
    """The letter for a course mark."""
    for floor, name in LETTERS:
        if grade >= floor:
            return name
    return "F"


def report_line(student):
    """One line of the class report."""
    grade = final_grade(student)
    return f"{student.name}: {grade:.1f} ({letter(grade)})"


def class_report(students):
    """The report for a whole class, by name."""
    ordered = sorted(students, key=lambda s: s.name)
    return "\n".join(report_line(s) for s in ordered)


def missing_work(student):
    """Categories in which something was not handed in."""
    return sorted(c for c, scores in student.scores.items() if None in scores)
